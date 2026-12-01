// Rules window. Talks to Rust only through the commands registered in lib.rs.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

let state = null;
let S = {};
const $ = (id) => document.getElementById(id);

function send(command) {
  return invoke("send", { command }).then(refresh);
}

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  Object.assign(node, props);
  for (const child of children) node.append(child);
  return node;
}

function option(label, checked, onChange, title) {
  const input = el("input", { type: "checkbox", checked });
  input.addEventListener("change", () => onChange(input.checked));
  const wrapper = el("label", { title: title || "" }, input, label);
  return wrapper;
}

function update(rule, patch) {
  send({ cmd: "updateRule", rule: { ...rule, ...patch } });
}

function renderRules() {
  const list = $("rules");
  list.replaceChildren();
  const rules = state.view.config.rules;
  $("empty").hidden = rules.length > 0;
  for (const rule of rules) {
    const isProcess = rule.kind === "process";
    const subtitle = isProcess
      ? `${S.kindProcess} · ${rule.processName ?? ""}`
      : `${S.kindApp} · ${rule.bundleID ?? rule.appPath ?? ""}`;

    const toggle = el("input", { type: "checkbox", checked: rule.enabled, role: "switch" });
    toggle.setAttribute("aria-label", rule.name);
    toggle.addEventListener("change", () => update(rule, { enabled: toggle.checked }));

    const remove = el("button", { type: "button", className: "danger", textContent: "✕", title: S.remove });
    remove.setAttribute("aria-label", `${S.remove} ${rule.name}`);
    remove.addEventListener("click", () => send({ cmd: "removeRule", id: rule.id }));

    const opts = el("div", { className: "rule-opts" },
      option(S.optDisplay, rule.preventDisplaySleep, (v) => update(rule, { preventDisplaySleep: v })),
      option(S.optAcOnly, rule.onlyOnAC, (v) => update(rule, { onlyOnAC: v })));
    if (isProcess && state.view.platform !== "windows") {
      opts.append(option(S.optTerminal, rule.requireTerminal, (v) => update(rule, { requireTerminal: v }), S.optTerminalHelp));
    }

    list.append(el("li", { className: `rule${rule.enabled ? "" : " off"}` },
      el("div", { className: "rule-head" },
        el("span", { className: "rule-icon", textContent: isProcess ? ">_" : "▢", ariaHidden: "true" }),
        el("div", { className: "rule-text" },
          el("div", { className: "rule-name", textContent: rule.name }),
          el("div", { className: "rule-sub", textContent: subtitle, title: subtitle })),
        toggle, remove),
      opts));
  }
}

function render() {
  const v = state.view;
  document.documentElement.lang = S.lang;
  document.title = S.windowTitle;
  for (const node of document.querySelectorAll("[data-s]")) node.textContent = S[node.dataset.s] ?? "";
  $("summary").textContent = v.summary;
  $("enabled").checked = v.config.enabled;
  $("lid").checked = v.config.neverWithLidClosed;
  $("autostart").checked = state.autostart;
  $("rules-path").textContent = v.rulesPathDisplay;
  $("rules-path").title = v.rulesPathDisplay;
  $("process-name").placeholder = S.processPlaceholder;
  $("apps-search").placeholder = S.searchApps;
  renderRules();
}

async function refresh() {
  state = await invoke("get_state");
  S = state.strings;
  render();
}

let apps = [];
function renderApps() {
  const query = $("apps-search").value.trim().toLowerCase();
  const list = $("apps-list");
  list.replaceChildren();
  const shown = apps.filter((a) => !query || a.name.toLowerCase().includes(query) || a.path.toLowerCase().includes(query)).slice(0, 200);
  $("apps-empty").hidden = shown.length > 0;
  for (const app of shown) {
    const button = el("button", { type: "button", title: app.path },
      el("span", { textContent: app.name }),
      el("span", { className: "tag", textContent: app.running ? "●" : "" }));
    button.addEventListener("click", () => {
      $("apps-dialog").close();
      send({ cmd: "addRule", rule: { kind: "app", name: app.name, bundleID: app.bundleID ?? undefined, appPath: app.path } });
    });
    list.append(el("li", {}, button));
  }
}

$("enabled").addEventListener("change", (e) => send({ cmd: e.target.checked ? "enable" : "disable" }));
$("lid").addEventListener("change", (e) => send({ cmd: "setNeverWithLidClosed", value: e.target.checked }));
$("autostart").addEventListener("change", async (e) => {
  try { await invoke("set_autostart", { enabled: e.target.checked }); } finally { refresh(); }
});
$("reveal").addEventListener("click", () => invoke("reveal_config"));
$("choose-app").addEventListener("click", () => invoke("choose_app").then(refresh));
$("add-running").addEventListener("click", async () => {
  $("apps-search").value = "";
  $("apps-dialog").showModal();
  apps = await invoke("list_apps");
  renderApps();
  $("apps-search").focus();
});
$("apps-search").addEventListener("input", renderApps);
$("add-process").addEventListener("click", () => {
  $("process-form").hidden = false;
  $("process-name").focus();
});
$("process-cancel").addEventListener("click", () => { $("process-form").hidden = true; });
$("process-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const name = $("process-name").value.trim();
  if (!name || /[\\/]/.test(name)) return;
  $("process-name").value = "";
  $("process-form").hidden = true;
  send({ cmd: "addRule", rule: { kind: "process", name, processName: name } });
});

listen("state-changed", refresh);
refresh();
