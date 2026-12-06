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
    $("appVersion").textContent = "v" + info.appVersion;
  } catch {}
  refreshModels();
  pollEngine();
  refreshCheckpoints();
  startEnabledMcp();
  loadAlertsView();
  loadVoiceView();
  setTimeout(() => checkUpdates(true), 5000);
})();
