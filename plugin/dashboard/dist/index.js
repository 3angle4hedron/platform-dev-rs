/* phone dashboard page (/phone): devices, Launch Lobotomy Labs Agent (Android), Mirror, reverse,
 * screenshot and logcat. Plain IIFE using the Lobotomy Labs web dashboard SDK. Every call goes to
 * /api/plugins/phone, which runs the Rust `platform-dev phone ...` CLI with fixed argv.
 */
(function () {
  var SDK = window.__HERMES_PLUGIN_SDK__;
  if (!SDK || !window.__HERMES_PLUGINS__) return;
  var React = SDK.React;
  var useState = SDK.hooks.useState;
  var useEffect = SDK.hooks.useEffect;
  var useCallback = SDK.hooks.useCallback;
  var h = React.createElement;
  var API = "/api/plugins/phone";

  var card = { background: "var(--card, #1a1726)", border: "1px solid var(--border, #302b44)", borderRadius: 10, padding: 14, marginBottom: 12 };
  var row = { display: "flex", gap: 10, alignItems: "center", padding: "8px 10px", borderRadius: 8, border: "1px solid transparent" };
  var btn = { padding: "6px 12px", borderRadius: 7, border: "1px solid var(--border, #4a4366)", background: "var(--primary, #6d4fd6)", color: "#fff", cursor: "pointer", fontSize: 13 };
  var btnAlt = { padding: "6px 12px", borderRadius: 7, border: "1px solid var(--border, #4a4366)", background: "transparent", color: "inherit", cursor: "pointer", fontSize: 13 };
  var mono = { fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace", fontSize: 12 };
  var input = { padding: "6px 8px", borderRadius: 7, border: "1px solid var(--border, #4a4366)", background: "transparent", color: "inherit", fontSize: 13, minWidth: 150 };

  function post(path, body) {
    return fetch(API + path, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body || {}) })
      .then(function (r) { return r.json().then(function (j) { if (!r.ok) throw new Error(j.detail || ("HTTP " + r.status)); return j; }); });
  }

  function PhonePage() {
    var devicesState = useState(null);
    var devices = devicesState[0], setDevices = devicesState[1];
    var statusState = useState(null);
    var status = statusState[0], setStatus = statusState[1];
    var logState = useState("");
    var log = logState[0], setLog = logState[1];
    var busyState = useState(false);
    var busy = busyState[0], setBusy = busyState[1];
    var addrState = useState("");
    var addr = addrState[0], setAddr = addrState[1];
    var codeState = useState("");
    var code = codeState[0], setCode = codeState[1];
    var connState = useState("");
    var conn = connState[0], setConn = connState[1];

    var refresh = useCallback(function () {
      fetch(API + "/status").then(function (r) { return r.json(); }).then(function (s) {
        setStatus(s);
        setDevices({ devices: s.devices || [], default: s.default });
      }).catch(function (e) { setLog(String((e && e.message) || e)); });
    }, []);

    useEffect(function () { refresh(); }, [refresh]);

    function act(path, body, label) {
      setBusy(true);
      setLog(label + "…");
      post(path, body).then(function (r) {
        if (path === "/launch" || path === "/mirror") {
          setLog(label + " started" + (r.pid ? " (pid " + r.pid + ")" : ""));
        } else {
          setLog((r.stdout || "") + (r.stderr || "") || label + " done");
        }
        refresh();
      }).catch(function (e) { setLog(label + " failed: " + String((e && e.message) || e)); })
        .then(function () { setBusy(false); });
    }

    var list = (devices && devices.devices) || [];
    var def = devices && devices.default;
    return h("div", { style: { padding: 18, maxWidth: 1000, margin: "0 auto" } },
      h("div", { style: { display: "flex", alignItems: "center", gap: 12, marginBottom: 14 } },
        h("h1", { style: { fontSize: 22, fontWeight: 600, margin: 0 } }, "Phone"),
        h("span", { style: { opacity: 0.7, fontSize: 13 } }, status && status.version ? status.version : "platform-dev"),
        h("span", { style: { flex: 1 } }),
        h("button", { style: btnAlt, onClick: refresh, disabled: busy }, "Refresh")
      ),
      h("div", { style: card },
        h("div", { style: { fontWeight: 600, marginBottom: 8 } }, "Devices"),
        list.length === 0 ? h("div", { style: { opacity: 0.7 } }, "No phones attached. Enable USB debugging or Wireless debugging on the phone.") : null,
        list.map(function (d) {
          return h("div", { key: d.serial, style: { ...row, background: d.serial === def ? "rgba(109,79,214,0.16)" : "transparent" } },
            h("span", { style: { ...mono, flex: 1 } }, d.serial),
            h("span", { style: { ...mono, opacity: 0.7 } }, d.model || "-"),
            h("span", { style: { fontSize: 11, padding: "2px 7px", borderRadius: 999, background: d.state === "device" ? "#1f3a2a" : "#4a1f24", color: d.state === "device" ? "#86efac" : "#fca5a5" } }, d.state),
            d.serial === def ? h("span", { style: { fontSize: 11, opacity: 0.7 } }, "default") : null
          );
        })
      ),
      h("div", { style: card },
        h("div", { style: { fontWeight: 600, marginBottom: 8 } }, "Actions"),
        h("div", { style: { display: "flex", gap: 8, flexWrap: "wrap" } },
          h("button", { style: btn, disabled: busy, onClick: function () { act("/launch", { app: "ai.lobotomy.mobile" }, "Launch Lobotomy Labs Agent (Android)"); } }, "Launch Lobotomy Labs Agent (Android)"),
          h("button", { style: btnAlt, disabled: busy, onClick: function () { act("/mirror", {}, "Mirror phone"); } }, "Mirror phone"),
          h("button", { style: btnAlt, disabled: busy, onClick: function () { act("/reverse", { port: 9120 }, "Reverse tcp:9120"); } }, "Reverse gateway port"),
          h("button", { style: btnAlt, disabled: busy, onClick: function () { act("/screenshot", {}, "Screenshot"); } }, "Screenshot"),
          h("button", { style: btnAlt, disabled: busy, onClick: function () { act("/logcat", { lines: 200 }, "Logcat"); } }, "Logcat")
        )
      ),
      h("div", { style: card },
        h("div", { style: { fontWeight: 600, marginBottom: 8 } }, "Wireless debugging"),
        h("div", { style: { opacity: 0.7, fontSize: 12, marginBottom: 8 } },
          "Android 11+: Developer options → Wireless debugging → Pair device with pairing code (pairing IP:port + 6-digit code), then the connect port from the Wireless debugging screen. USB-attached phones can also use the Reverse button above."),
        h("div", { style: { display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" } },
          h("input", { style: input, placeholder: "pair ip:port", value: addr, onChange: function (e) { setAddr(e.target.value); } }),
          h("input", { style: input, placeholder: "6-digit code", value: code, onChange: function (e) { setCode(e.target.value); } }),
          h("input", { style: input, placeholder: "connect ip:port (optional)", value: conn, onChange: function (e) { setConn(e.target.value); } }),
          h("button", {
            style: btn,
            disabled: busy || !addr.trim() || !code.trim(),
            onClick: function () { act("/wireless-pair", { address: addr.trim(), code: code.trim(), connect: conn.trim() || undefined }, "Wireless pair"); }
          }, "Pair + connect")
        )
      ),
      h("div", { style: card },
        h("div", { style: { fontWeight: 600, marginBottom: 8 } }, "Output"),
        h("pre", { style: { ...mono, whiteSpace: "pre-wrap", maxHeight: 320, overflow: "auto", margin: 0 } }, log || "")
      )
    );
  }

  window.__HERMES_PLUGINS__.register("phone", PhonePage);
})();
