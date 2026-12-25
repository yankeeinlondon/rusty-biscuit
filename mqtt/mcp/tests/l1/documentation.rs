//! The host configurations in the documentation work.

use serde_json::{Value, json};

use crate::fake::{Fake, Reply};
use crate::session::Session;

#[tokio::test]
async fn every_documented_host_configuration_is_a_plain_argument_vector() {
    let page = include_str!("../../../docs/mcp.md");
    let blocks = page.split("```json\n").skip(1).map(|rest| rest.split("```").next().unwrap());
    let servers: Vec<Value> = blocks
        .filter_map(|block| serde_json::from_str::<Value>(block).unwrap()["mcpServers"].get("mqtt").cloned())
        .collect();
    let vectors: Vec<Vec<String>> = servers
        .iter()
        .map(|server| {
            assert_eq!(server.as_object().unwrap().len(), 2, "no environment, and so no credentials");
            let arguments = server["args"].as_array().unwrap().iter();
            std::iter::once(&server["command"]).chain(arguments).map(|part| part.as_str().unwrap().to_string()).collect()
        })
        .collect();
    assert_eq!(vectors.len(), 2, "one native and one in a container");
    for vector in &vectors {
        for part in vector {
            assert!(!part.contains(['$', '~', '|', ';', '`', ' ']), "needs a shell: {part:?}");
            assert!(!["sh", "bash", "-c", "-t", "-it", "--tty"].contains(&part.as_str()), "{part:?}");
        }
    }
    assert_eq!(vectors[1][..3], ["docker", "exec", "-i"]);
    let program = |vector: &[String]| {
        let start = vector.iter().position(|part| part.ends_with("mqtt-mcp")).unwrap();
        vector[start + 1..].to_vec()
    };
    for vector in &vectors {
        assert_eq!(program(vector)[0], "--runtime-dir", "the only option it needs");
        assert_eq!(program(vector).len(), 2);
    }

    // The same argument vector, with a directory that exists here.
    let fake = Fake::new(|_| Reply::Data(json!({ "items": [] }))).await;
    let session = Session::start(&fake.runtime_dir()).await;
    assert_eq!(session.call("mqtt_connections", json!({})).await.0["ok"], true);
    assert_eq!(session.end().await.code, Some(0));
}
