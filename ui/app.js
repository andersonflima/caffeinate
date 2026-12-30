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
    const R = window.CaffeinateRules;
    const isProcess = rule.kind === "process";
    const isAny = rule.kind === "anyTerminal";
    const technical = isAny ? S.anyTerminal : isProcess
      ? `${S.kindProcess} · ${rule.processName ?? ""}`
      : `${S.kindApp} · ${rule.bundleID ?? rule.appPath ?? ""}`;
    const subtitle = el("div", { className: "rule-sub", title: technical }, el("span", { textContent: R.sentence(rule, S) }));
    const status = R.statusNode(rule, state.view, S);

    const toggle = el("input", { type: "checkbox", checked: rule.enabled, role: "switch" });
    toggle.setAttribute("aria-label", rule.name);
    toggle.addEventListener("change", () => update(rule, { enabled: toggle.checked }));

    const remove = el("button", { type: "button", className: "danger", textContent: "✕", title: S.remove });
    remove.setAttribute("aria-label", `${S.remove} ${rule.name}`);
    remove.addEventListener("click", () => send({ cmd: "removeRule", id: rule.id }));

    const opts = el("div", { className: "rule-opts" },
      option(S.optDisplay, rule.preventDisplaySleep, (v) => update(rule, { preventDisplaySleep: v })),
      option(S.optAcOnly, rule.onlyOnAC, (v) => update(rule, { onlyOnAC: v })));
    if (isProcess) {
      opts.append(option(S.optTerminal, rule.requireTerminal, (v) => update(rule, { requireTerminal: v }), S.optTerminalHelp));
    }

    list.append(el("li", { className: `rule${rule.enabled ? "" : " off"}` },
      el("div", { className: "rule-head" },
        el("span", { className: "rule-icon", textContent: isAny ? "⌘" : isProcess ? ">_" : "▢", ariaHidden: "true" }),
        el("div", { className: "rule-text" },
          el("div", { className: "rule-name", textContent: R.label(rule, S) }),
          subtitle,
          ...(status ? [status] : [])),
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
  const lang = $("language");
  lang.replaceChildren(
    el("option", { value: "", textContent: S.languageSystem }),
    el("option", { value: "pt", textContent: S.languagePt }),
    el("option", { value: "en", textContent: S.languageEn }));
  lang.value = v.language ?? "";
  $("terminal-banner").hidden = !v.suggestAnyTerminal;
  $("rules-path").textContent = v.rulesPathDisplay;
  $("rules-path").title = v.rulesPathDisplay;
  $("programs-search").placeholder = S.searchPrograms;
  $("typed-name").placeholder = "claude";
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
$("language").addEventListener("change", (e) => send({ cmd: "setLanguage", value: e.target.value || null }));
$("add-any-terminal").addEventListener("click", () => invoke("add_any_terminal").then(refresh));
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

// ---- Terminal program picker -------------------------------------------
let programs = { running: [], suggestions: [] };
const CATEGORY = { aiAgent: "categoryAi", build: "categoryBuild", transfer: "categoryTransfer", other: "categoryOther" };

function initials(name) {
  const words = name.replace(/[()]/g, "").split(/[\s.-]+/).filter(Boolean);
  return (words.length > 1 ? words[0][0] + words[1][0] : name.slice(0, 2)).toUpperCase();
}

function alreadyAdded(key) {
  return state.view.config.rules.some((r) => r.kind === "process" && (r.processName ?? "").toLowerCase() === key);
}

async function addProgram(key) {
  await invoke("add_program", { key });
  await refresh();
  renderPrograms();
}

function addButton(key) {
  const added = alreadyAdded(key);
  const button = el("button", { type: "button", className: added ? "" : "primary", textContent: added ? `✓ ${S.added}` : S.add, disabled: added });
  button.addEventListener("click", () => addProgram(key));
  return button;
}

function renderPrograms() {
  const query = $("programs-search").value.trim().toLowerCase();
  const hit = (name, key) => !query || name.toLowerCase().includes(query) || key.includes(query);

  const list = $("running-list");
  list.replaceChildren();
  const running = programs.running.filter((p) => hit(p.name, p.key));
  $("running-empty").hidden = running.length > 0;
  for (const program of running) {
    const where = program.terminals.length ? S.inTerminal.replace("{terminal}", program.terminals.join(", ")) : "";
    const count = program.processes === 1 ? S.processCountOne : S.processCountMany.replace("{n}", program.processes);
    const meta = [S[CATEGORY[program.category]], where, count].filter(Boolean).join(" · ");
    const badge = el("span", { className: `badge ${program.category}`, textContent: initials(program.name) });
    badge.setAttribute("aria-hidden", "true");
    list.append(el("li", { className: "program" },
      badge,
      el("div", { className: "program-text" },
        el("div", { className: "program-name", textContent: program.name }),
        el("div", { className: "program-meta", textContent: meta })),
      addButton(program.key)));
  }

  const groups = $("suggestion-groups");
  groups.replaceChildren();
  groups.className = "groups";
  if (hit(S.anyTerminal, "terminal")) {
    const hasAny = state.view.config.rules.some((r) => r.kind === "anyTerminal");
    const chip = el("button", { type: "button", className: "chip", disabled: hasAny, title: S.anyTerminalHelp });
    chip.append(hasAny ? `✓ ${S.anyTerminal}` : `+ ${S.anyTerminal}`);
    chip.addEventListener("click", async () => { await invoke("add_any_terminal"); await refresh(); renderPrograms(); });
    groups.append(el("div", {}, el("p", { className: "group-title", textContent: S.categoryTerminals }), el("div", { className: "chips" }, chip)));
  }
  for (const group of programs.suggestions) {
    const items = group.items.filter((i) => hit(i.name, i.key));
    if (!items.length) continue;
    const chips = el("div", { className: "chips" });
    for (const item of items) {
      const added = alreadyAdded(item.key);
      const chip = el("button", { type: "button", className: "chip", disabled: added });
      if (item.running) {
        const dot = el("span", { className: "dot on", title: S.runningNow });
        chip.append(dot);
      }
      chip.append(added ? `✓ ${item.name}` : `+ ${item.name}`);
      chip.setAttribute("aria-label", `${added ? S.added : S.add}: ${item.name}${item.running ? ` (${S.runningNow})` : ""}`);
      chip.addEventListener("click", () => addProgram(item.key));
      chips.append(chip);
    }
    groups.append(el("div", {}, el("p", { className: "group-title", textContent: S[CATEGORY[group.category]] }), chips));
  }
}

let probeTimer = null;
function probeTyped() {
  clearTimeout(probeTimer);
  const name = $("typed-name").value.trim();
  const feedback = $("typed-feedback");
  if (!name) { feedback.textContent = ""; feedback.className = "feedback"; return; }
  probeTimer = setTimeout(async () => {
    const probe = await invoke("probe_program", { name });
    if (!probe.valid) {
      feedback.textContent = S.typedInvalid;
      feedback.className = "feedback bad";
    } else if (probe.running > 0) {
      feedback.textContent = `${probe.name} — ${S.typedRunning.replace("{n}", probe.running)}`;
      feedback.className = "feedback ok";
    } else {
      feedback.textContent = S.typedNotRunning;
      feedback.className = "feedback";
    }
  }, 250);
}

$("add-program").addEventListener("click", async () => {
  $("programs-search").value = "";
  $("typed-name").value = "";
  $("typed-feedback").textContent = "";
  $("advanced").open = false;
  $("programs-dialog").showModal();
  programs = await invoke("list_terminal_programs");
  renderPrograms();
  $("programs-search").focus();
});
$("programs-close").addEventListener("click", () => $("programs-dialog").close());
$("programs-search").addEventListener("input", renderPrograms);
$("typed-name").addEventListener("input", probeTyped);
$("typed-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const name = $("typed-name").value.trim();
  const probe = await invoke("probe_program", { name });
  if (!probe.valid) { probeTyped(); return; }
  await addProgram(name.toLowerCase());
  $("typed-name").value = "";
  $("typed-feedback").textContent = "";
});

listen("state-changed", refresh);
refresh();
