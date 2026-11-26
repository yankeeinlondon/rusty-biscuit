use evidence_client::git_inputs::ObjectId;
use evidence_client::migration::{
    AUTHORITY_PATH, Authority, AuthorityCache, AuthoritySource, MainAuthority, MainFileError,
    read_authority,
};
use evidence_client::RepositoryContext;

use crate::common::ready;

const MAIN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const NEWER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

struct Forge {
    commit: &'static str,
    file: Result<Vec<u8>, MainFileError>,
}

#[async_trait::async_trait]
impl MainAuthority for Forge {
    async fn main_commit(&self, repository: &RepositoryContext) -> Result<ObjectId, MainFileError> {
        assert_eq!(repository.repository_id, 1_131_837_348);
        Ok(ObjectId(self.commit.to_owned()))
    }

    async fn file(
        &self, _: &RepositoryContext, commit: &ObjectId, path: &str,
    ) -> Result<Vec<u8>, MainFileError> {
        assert_eq!(commit.0, self.commit);
        assert_eq!(path, AUTHORITY_PATH);
        self.file.clone()
    }
}

fn state(state: &str) -> Vec<u8> {
    format!(r#"{{"kind":"cutover_state","reason":"operator","schema_version":1,"state":"{state}"}}"#).into_bytes()
}

fn read(forge: &Forge, cache: Option<&AuthorityCache>) -> evidence_client::migration::AuthorityReading {
    ready(read_authority(forge, &RepositoryContext::rusty_biscuit(), cache))
}

#[test]
fn a_pull_request_cannot_select_its_own_authority() {
    let main = Forge { commit: MAIN, file: Ok(state("notes")) };
    let pr = Forge { commit: NEWER, file: Ok(state("r2")) };
    assert_eq!(read(&pr, None).authority, Authority::R2);
    let reading = read(&main, None);
    assert_eq!(reading.authority, Authority::Notes);
    assert_eq!(reading.commit, Some(ObjectId(MAIN.to_owned())));
    assert!(matches!(reading.source, AuthoritySource::CanonicalMain(_)));
}

#[test]
fn cache_round_trips_and_updates_only_after_valid_live_reads() {
    let home = tempfile::tempdir().unwrap();
    let cache = AuthorityCache::under(home.path());
    let outage = Forge { commit: MAIN, file: Err(MainFileError::Disconnected("offline".to_owned())) };
    assert_eq!(read(&outage, Some(&cache)).authority, Authority::Paused);
    for (commit, word, authority) in [(MAIN, "notes", Authority::Notes), (NEWER, "r2", Authority::R2)] {
        let live = Forge { commit, file: Ok(state(word)) };
        assert_eq!(read(&live, Some(&cache)).authority, authority);
        let offline = read(&outage, Some(&cache));
        assert_eq!(offline.authority, authority);
        assert_eq!(offline.commit, Some(ObjectId(commit.to_owned())));
        assert!(matches!(offline.source, AuthoritySource::LocalCache(_)));
    }
    assert_eq!(read(&outage, None).authority, Authority::Paused);
    let corrupt = Forge { commit: NEWER, file: Ok(state("broken")) };
    assert_eq!(read(&corrupt, Some(&cache)).authority, Authority::Paused);
    let denied = Forge { commit: NEWER, file: Err(MainFileError::Invalid("HTTP 403".to_owned())) };
    assert_eq!(read(&denied, Some(&cache)).authority, Authority::Paused);
    let missing = Forge { commit: NEWER, file: Err(MainFileError::Invalid("HTTP 404".to_owned())) };
    assert_eq!(read(&missing, Some(&cache)).authority, Authority::Paused);
    assert_eq!(read(&outage, Some(&cache)).authority, Authority::R2);
}

/// The cache this client writes is owned by its user even where new files
/// default to `Administrators`, so the next disconnected read finds it; a
/// cache file the client did not create that way is still refused.
#[cfg(windows)]
#[test]
fn a_cache_written_where_new_files_default_to_administrators_is_read_back() {
    use crate::common::windows_owner::{ADMINISTRATORS, make_administrators_the_default_owner};

    // Not elevated, the default cannot be moved, and only the ordinary
    // round trip below is proved.
    let forced = make_administrators_the_default_owner();
    let home = tempfile::tempdir().unwrap();
    let cache = AuthorityCache::under(home.path());
    let live = Forge { commit: MAIN, file: Ok(state("r2")) };
    let outage = Forge { commit: MAIN, file: Err(MainFileError::Disconnected("offline".to_owned())) };
    assert_eq!(read(&live, Some(&cache)).authority, Authority::R2);
    let offline = read(&outage, Some(&cache));
    assert_eq!(offline.authority, Authority::R2, "{offline:?}");
    assert!(matches!(offline.source, AuthoritySource::LocalCache(_)), "{offline:?}");

    if forced {
        let cached = evidence_client::config::config_path(home.path()).with_file_name("authority.json");
        let bytes = std::fs::read(&cached).unwrap();
        std::fs::remove_file(&cached).unwrap();
        std::fs::write(&cached, bytes).unwrap();
        let foreign = read(&outage, Some(&cache));
        assert_eq!(foreign.authority, Authority::Paused, "an Administrators-owned cache is refused");
        let AuthoritySource::Unreadable(why) = foreign.source else { panic!("{foreign:?}") };
        assert!(why.contains(ADMINISTRATORS), "{why}");
    }
}

#[test]
fn authority_document_refuses_invalid_fields_with_locations() {
    let cases = [
        (r#"{"kind":"cutover_state","reason":"x","schema_version":1}"#, "state"),
        (r#"{"kind":"cutover_state","reason":"x","schema_version":1,"state":null}"#, "state"),
        (r#"{"kind":"cutover_state","reason":"x","schema_version":1,"state":3}"#, "state"),
        (r#"{"kind":"cutover_state","reason":"x","schema_version":1,"state":""}"#, "state"),
        (r#"{"kind":"cutover_state","schema_version":1,"state":"r2"}"#, "reason"),
        (r#"{"kind":"cutover_state","schema_version":1,"reason":null,"state":"r2"}"#, "reason"),
        (r#"{"kind":"cutover_state","schema_version":1,"reason":3,"state":"r2"}"#, "reason"),
        (r#"{"kind":"cutover_state","schema_version":1,"reason":"","state":"r2"}"#, "reason"),
        (r#"{"kind":"cutover_state","reason":"x","schema_version":2,"state":"r2"}"#, "version"),
        (r#"{"kind":"cutover_state","reason":"x","schema_version":1,"state":"notes","state":"r2"}"#, "state"),
        (r#"{"kind":"cutover_state","reason":"x","schema_version":1,"state":"r2"} x"#, AUTHORITY_PATH),
        (r#"{"extra":1,"kind":"cutover_state","reason":"x","schema_version":1,"state":"r2"}"#, "extra"),
    ];
    for (bytes, location) in cases {
        let reading = read(&Forge { commit: MAIN, file: Ok(bytes.as_bytes().to_vec()) }, None);
        assert_eq!(reading.authority, Authority::Paused);
        let AuthoritySource::Unreadable(why) = reading.source else { panic!("{reading:?}") };
        assert!(why.contains(AUTHORITY_PATH) && why.contains(location), "{why}");
    }
}

#[test]
fn an_abbreviated_ref_never_selects_authority() {
    let forge = Forge { commit: "aaaa", file: Ok(state("r2")) };
    assert_eq!(read(&forge, None).authority, Authority::Paused);
}

#[test]
fn empty_hosted_credentials_are_absent_and_cannot_supply_writer_capability() {
    use evidence_client::config::{WRITER_VARIABLES, from_variables, writer};
    assert!(from_variables(|_| Some(String::new())).unwrap().is_none());
    let error = writer(|_| Some(String::new())).unwrap_err();
    assert!(error.to_string().contains("EVIDENCE_R2_"));
    let error = from_variables(|key| {
        Some(if key == WRITER_VARIABLES[0] { "https://example.invalid" } else { "" }.to_owned())
    }).unwrap_err();
    assert!(error.to_string().contains("EVIDENCE_R2_BUCKET"));
}
