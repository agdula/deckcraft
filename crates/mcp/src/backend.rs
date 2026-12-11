//! Where MCP tool calls end up: a control-channel method call.

#[cfg(not(target_arch = "wasm32"))]
use craft::automation::client::{ConnectError, ControlClient};
use serde_json::Value;

/// Something that answers control-channel methods (`engine.execute`, `document.inspect`,
/// `ui.pointer`, `ui.render`, …). See `deckcraft_ui_egui::control` for the full list.
pub trait Backend {
    /// Call one method. `Ok` carries the `result`, `Err` the error message.
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String>;
    /// True when a real UI is attached (`ui.screenshot`, `ui.click`, dialogs… work).
    fn has_ui(&self) -> bool;
    /// Short human description ("headless", "connected to 127.0.0.1:7979").
    fn describe(&self) -> String;
}

#[cfg(not(target_arch = "wasm32"))]
/// A running DeckCraft app, reached through its authenticated loopback control port.
pub struct Remote {
    addr: String,
    token: String,
    client: Option<ControlClient>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Remote {
    /// Authenticate with `token` at `addr` (`127.0.0.1:7979`), failing fast when nothing is listening.
    pub fn connect(addr: &str, token: &str) -> std::io::Result<Self> {
        let client = Self::connect_client(addr, token)?;
        Ok(Self { addr: addr.to_string(), token: token.to_string(), client: Some(client) })
    }

    /// The control-channel address used for connections.
    pub fn addr(&self) -> &str {
        &self.addr
    }

    fn connect_client(addr: &str, token: &str) -> std::io::Result<ControlClient> {
        let address = offline_control_addr(addr)?;
        if address.ip() != std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST) {
            return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "control credentials are restricted to 127.0.0.1"));
        }
        ControlClient::connect(address, token).map_err(|error| match error {
            ConnectError::Refused(_) => std::io::Error::new(std::io::ErrorKind::PermissionDenied, error.to_string()),
            error => std::io::Error::other(error.to_string()),
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Backend for Remote {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        if method == crate::headless::FOLDERS_METHOD {
            return Err(format!(
                "the app at {} was started with --control, so agent folders don't apply: nothing confines the files it opens and saves",
                self.addr
            ));
        }
        // Replacing an unusable connection before sending cannot replay a mutation.
        if self.client.as_ref().is_none_or(|client| !client.is_usable()) {
            self.client = None;
            self.client = Some(
                Self::connect_client(&self.addr, &self.token).map_err(|error| format!("DeckCraft app at {} is not reachable: {error}", self.addr))?,
            );
        }
        let client = self.client.as_mut().ok_or_else(|| format!("DeckCraft app at {} is not connected", self.addr))?;
        match client.call(method, params) {
            Err(error) if client.is_broken() => {
                // Once sent, a lost reply leaves the outcome unknown; replay could apply the edit twice.
                self.client = None;
                Err(format!(
                    "lost the reply from the DeckCraft app at {} ({error}); the command may or may not have run, check the document before retrying",
                    self.addr
                ))
            }
            result => result,
        }
    }

    fn has_ui(&self) -> bool {
        true
    }

    fn describe(&self) -> String {
        format!("connected to the DeckCraft app at {}", self.addr)
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn control_credentials_never_leave_ipv4_loopback() {
        for addr in ["192.0.2.1:7979", "[::1]:7979"] {
            let error = match Remote::connect(addr, TOKEN) {
                Ok(_) => panic!("a non-127.0.0.1 connection was accepted"),
                Err(error) => error,
            };
            assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        }
    }

    fn authenticate(stream: TcpStream) -> BufReader<TcpStream> {
        stream.set_read_timeout(Some(Duration::from_secs(5))).expect("read timeout");
        stream.set_write_timeout(Some(Duration::from_secs(5))).expect("write timeout");
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).expect("auth request");
        reader.get_mut().write_all(b"{\"id\":1,\"ok\":true,\"result\":{\"authenticated\":true}}\n").expect("auth reply");
        reader
    }

    fn request(reader: &mut BufReader<TcpStream>) -> Value {
        let mut line = String::new();
        reader.read_line(&mut line).expect("request");
        serde_json::from_str(&line).expect("request JSON")
    }

    fn answer(reader: &mut BufReader<TcpStream>, request: &Value) {
        writeln!(reader.get_mut(), "{}", json!({"id": request["id"], "ok": true, "result": null})).expect("reply");
    }

    fn answer_until_closed(mut reader: BufReader<TcpStream>) -> Vec<Value> {
        let mut calls = Vec::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).expect("request or EOF") == 0 {
                return calls;
            }
            let call = serde_json::from_str(&line).expect("request JSON");
            answer(&mut reader, &call);
            calls.push(call);
        }
    }

    #[test]
    fn lost_reply_is_not_resent() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr").to_string();
        let peer = std::thread::spawn(move || {
            let mut first = authenticate(listener.accept().expect("first connection").0);
            let mutation = request(&mut first);
            drop(first);
            let fresh = authenticate(listener.accept().expect("fresh connection").0);
            let mut calls = vec![mutation];
            calls.extend(answer_until_closed(fresh));
            calls
        });
        let mut remote = Remote::connect(&addr, TOKEN).expect("connect");
        let mutation = "engine.execute";
        let inspection = "document.inspect";
        let error = remote.call(mutation, json!({"command": "slide.new"})).expect_err("lost reply must be an error");
        assert!(error.contains("may or may not have run"), "{error}");
        assert!(remote.call(inspection, json!({})).is_ok());
        drop(remote);
        let calls = peer.join().expect("peer");
        let methods: Vec<_> = calls.iter().map(|call| call["method"].clone()).collect();
        assert_eq!(methods, vec![json!(mutation), json!(inspection)], "a lost mutation must not be replayed");
    }

    #[test]
    fn connection_closed_before_the_call_is_retried() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr").to_string();
        let (closed_tx, closed_rx) = std::sync::mpsc::channel();
        let peer = std::thread::spawn(move || {
            let first = authenticate(listener.accept().expect("first connection").0);
            first.get_ref().shutdown(std::net::Shutdown::Both).expect("close first connection");
            drop(first);
            closed_tx.send(()).expect("closed notification");
            let fresh = authenticate(listener.accept().expect("fresh connection").0);
            answer_until_closed(fresh)
        });
        let mut remote = Remote::connect(&addr, TOKEN).expect("connect");
        closed_rx.recv().expect("server closed the first connection");
        let method = "engine.execute";
        let params = json!({"command": "slide.new"});
        assert!(remote.call(method, params.clone()).is_ok(), "a request that never left must be sent on a fresh connection");
        drop(remote);
        let calls = peer.join().expect("peer");
        assert_eq!(calls.len(), 1, "only the unsent call is sent after reconnecting");
        assert_eq!(calls[0]["method"], method);
        assert_eq!(calls[0]["params"], params);
    }
}

/// Personal offline policy: accept loopback literals and localhost, without DNS.
fn offline_control_addr(addr: &str) -> std::io::Result<std::net::SocketAddr> {
    let parsed = if let Some((host, port)) = addr.rsplit_once(':') {
        if host.eq_ignore_ascii_case("localhost") {
            port.parse::<u16>().ok().map(|p| std::net::SocketAddr::from(([127, 0, 0, 1], p)))
        } else {
            addr.parse::<std::net::SocketAddr>().ok()
        }
    } else {
        None
    };
    parsed.filter(|sa| sa.ip().to_canonical().is_loopback()).ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::PermissionDenied, "Offline build: control connections are restricted to localhost; DNS is disabled")
    })
}

#[cfg(test)]
mod personal_offline_control_tests {
    #[test]
    fn offline_control_rejects_remote_addresses_before_dns() {
        for addr in ["example.invalid:123", "192.0.2.1:123", "[2001:db8::1]:123", "localhost.evil:123"] {
            assert_eq!(super::offline_control_addr(addr).unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
        }
        for addr in ["127.0.0.1:123", "localhost:123", "[::1]:123"] {
            assert!(super::offline_control_addr(addr).unwrap().ip().is_loopback());
        }
    }
}
