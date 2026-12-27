//! What the `engine` feature links: both MQTT clients and one SQLite. These
//! pin the versions' behavior that collection and storage are built on.

use sqlx::Connection as _;

/// Holding an acknowledgement until a message is stored needs manual mode.
#[test]
fn both_clients_can_withhold_acknowledgements() {
    let mut v4 = mqtt311::MqttOptions::new("client", ("localhost", 1883));
    v4.set_ack_mode(mqtt311::AckMode::Manual);
    assert_eq!(v4.ack_mode(), mqtt311::AckMode::Manual);
    let mut v5 = mqtt5::MqttOptions::new("client", ("localhost", 1883));
    v5.set_ack_mode(mqtt5::AckMode::Manual);
    assert_eq!(v5.ack_mode(), mqtt5::AckMode::Manual);
}

/// The bundled SQLite predates the WAL-reset fix, which is safe only while
/// the daemon is the sole writer and checkpointer. An upgrade that changes
/// this version should revisit that rule in `observed-mqtt/docs/dependencies.md`.
#[tokio::test]
async fn the_linked_sqlite_is_the_reviewed_one_and_supports_strict_tables() {
    let mut db = sqlx::SqliteConnection::connect("sqlite::memory:").await.unwrap();
    let version: String = sqlx::query_scalar("SELECT sqlite_version()").fetch_one(&mut db).await.unwrap();
    assert_eq!(version, "3.45.0");
    sqlx::query("CREATE TABLE t (n INTEGER NOT NULL) STRICT").execute(&mut db).await.unwrap();
    assert!(sqlx::query("INSERT INTO t VALUES ('x')").execute(&mut db).await.is_err());
}
