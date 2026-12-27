//! Windows: the task scheduler, through its COM interface.
//!
//! `schtasks.exe` would do as well, except that it prints in the user's language
//! and cannot print every path.

use std::path::Path;

use observed_mqtt::ipc::StopSignal;
use observed_mqtt::{Error, ErrorCode, ServiceProblem};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::TaskScheduler::{
    IRegisteredTask, ITaskFolder, ITaskService, TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN,
    TASK_STATE_QUEUED, TASK_STATE_RUNNING, TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::BSTR;

use super::{Definition, Found, Manager, task};

pub struct Scheduler {
    user: String,
}

impl Scheduler {
    pub fn of_this_user() -> Result<Self, Error> {
        match sniff::os::current_user_id() {
            Ok(sniff::os::StableUserId::WindowsSid(user)) => Ok(Self { user }),
            _ => Err(Error::service(ServiceProblem::Unavailable)),
        }
    }

    /// All users share the names of tasks.
    fn name(&self) -> BSTR {
        format!("observed-mqtt-{}", self.user).into()
    }

    /// `None` when there is no such task.
    fn task(&self, connection: &Connection) -> Result<Option<IRegisteredTask>, Error> {
        // SAFETY: COM is initialized for as long as `connection` exists.
        match unsafe { connection.folder.GetTask(&self.name()) } {
            Ok(task) => Ok(Some(task)),
            Err(error) => {
                let absent = [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND];
                if absent.iter().any(|code| code.to_hresult() == error.code()) {
                    Ok(None)
                } else {
                    Err(refused("reading the task", &error))
                }
            }
        }
    }
}

/// Text for people that Windows would add is in their language, so only the
/// number is kept.
fn refused(what: &str, error: &windows::core::Error) -> Error {
    let how = format!("{what} failed with code {:#010x}", error.code().0);
    Error::service_with(ServiceProblem::Refused, &how)
}

/// COM on this thread. It must not be kept across an `await`.
struct Com;

impl Com {
    fn start() -> windows::core::Result<Self> {
        // SAFETY: `drop` balances the call on the same thread.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: balances the successful call in `start`.
        unsafe { CoUninitialize() };
    }
}

struct Connection {
    // Dropped before COM ends, because fields are dropped in this order.
    folder: ITaskFolder,
    #[cfg_attr(not(test), allow(dead_code))]
    service: ITaskService,
    _com: Com,
}

impl Connection {
    fn open() -> windows::core::Result<Self> {
        let com = Com::start()?;
        let nothing = VARIANT::default();
        // SAFETY: COM is initialized on this thread, and the arguments outlive
        // the calls.
        let (service, folder) = unsafe {
            let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            service.Connect(&nothing, &nothing, &nothing, &nothing)?;
            let folder = service.GetFolder(&BSTR::from("\\"))?;
            (service, folder)
        };
        Ok(Self { folder, service, _com: com })
    }

    fn required() -> Result<Self, Error> {
        Self::open().map_err(|error| refused("opening the task scheduler", &error))
    }
}

impl Manager for Scheduler {
    async fn find(&self) -> Result<Found, Error> {
        let Ok(connection) = Connection::open() else { return Ok(Found::Unavailable) };
        let Some(task) = self.task(&connection)? else { return Ok(Found::Absent) };
        // SAFETY: COM is initialized for as long as `connection` exists.
        let (xml, state) = unsafe { (task.Xml(), task.State()) };
        let xml = xml.map_err(|error| refused("reading the task", &error))?;
        let state = state.map_err(|error| refused("reading the task", &error))?;
        let running = [TASK_STATE_RUNNING, TASK_STATE_QUEUED].contains(&state);
        Ok(match task::recognize(&xml.to_string(), &self.user) {
            Some(definition) => Found::Installed { definition, running },
            None => Found::Foreign,
        })
    }

    async fn register(&self, definition: &Definition) -> Result<(), Error> {
        let xml = task::render(definition, &self.user);
        let xml = xml.ok_or_else(|| Error::service(ServiceProblem::InvalidPath))?;
        let connection = Connection::required()?;
        let nothing = VARIANT::default();
        // SAFETY: COM is initialized for as long as `connection` exists, and the
        // arguments outlive the call. Windows registers all of it or nothing.
        let registered = unsafe {
            connection.folder.RegisterTask(
                &self.name(),
                &BSTR::from(xml),
                TASK_CREATE_OR_UPDATE.0,
                &nothing,
                &nothing,
                TASK_LOGON_INTERACTIVE_TOKEN,
                &nothing,
            )
        };
        registered.map(drop).map_err(|error| refused("registering the task", &error))
    }

    async fn start(&self) -> Result<(), Error> {
        let connection = Connection::required()?;
        let task = self.task(&connection)?.ok_or_else(|| Error::service(ServiceProblem::NotInstalled))?;
        // SAFETY: COM is initialized for as long as `connection` exists.
        let started = unsafe { task.Run(&VARIANT::default()) };
        started.map(drop).map_err(|error| refused("starting the task", &error))
    }

    async fn stop(&self, runtime_dir: &Path) -> Result<(), Error> {
        // The scheduler itself could only kill the daemon. One that does not
        // listen yet, or no longer, is on its way up or down.
        match StopSignal::send(runtime_dir) {
            Err(error) if error.code() != ErrorCode::DaemonUnavailable => Err(error),
            _ => Ok(()),
        }
    }

    async fn remove(&self) -> Result<(), Error> {
        let connection = Connection::required()?;
        // SAFETY: COM is initialized for as long as `connection` exists.
        let removed = unsafe { connection.folder.DeleteTask(&self.name(), 0) };
        removed.map_err(|error| refused("deleting the task", &error))
    }

    fn log_advice(&self) -> String {
        r"its log is %LOCALAPPDATA%\observed-mqtt\service.log".to_string()
    }

    fn start_advice(&self) -> &str {
        "It starts when you log in, and ends when you log out;"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Has Windows read the XML, but registers nothing.
    #[test]
    fn windows_understands_the_task_and_gives_it_back() {
        let scheduler = Scheduler::of_this_user().unwrap();
        let definition = Definition {
            program: r"C:\Program Files\50% & <more>\mqttd-service.exe".into(),
            config: r"C:\Users\Zoë 日本\it's\config.toml".into(),
            data_dir: r"C:\data dir".into(),
            runtime_dir: r"C:\run\".into(),
        };
        let xml = task::render(&definition, &scheduler.user).unwrap();
        let connection = Connection::required().unwrap();
        let mut read = BSTR::new();
        // SAFETY: COM is initialized for as long as `connection` exists.
        unsafe {
            let task = connection.service.NewTask(0).unwrap();
            task.SetXmlText(&BSTR::from(xml)).unwrap();
            task.XmlText(&raw mut read).unwrap();
        }
        assert_eq!(task::recognize(&read.to_string(), &scheduler.user), Some(definition), "{read}");
    }
}
