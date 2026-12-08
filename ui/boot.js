// Starts the app once every script has loaded.
(async function init() {
  loadSettingsView();
  renderPresets();
  renderAgentPicker();
  renderAgentsView();
  restoreStatus();
  buildTeamCards();
  await Promise.all(AGENT_ORDER.map(loadLessons));
  renderTeam();
  renderHistory();
  try {
    const info = await invoke("app_info");
    window.APP_HOME = info.home || "";
    $("appVersion").textContent = "v" + info.appVersion;
    seedHandoff(info.appVersion);
    seedKnowledgePacks(info.appVersion);
  } catch {}
  await refreshModels();
  $("setupPup").innerHTML = shibaSvg("lead", false);
  $("rerunSetup").onclick = openSetup;
  if (!settings.setupDone) openSetup();
  else autoStartEngines();
  pollEngine();
  refreshCheckpoints();
  startEnabledMcp();
  loadAlertsView();
  loadVoiceView();
  setTimeout(() => checkUpdates(true), 5000);
})();
