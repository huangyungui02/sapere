function (videoId) {
  const pending = { status: "pending" };
  if (location.origin !== "https://www.youtube.com" ||
      location.pathname !== "/watch" ||
      new URLSearchParams(location.search).get("v") !== videoId) {
    return pending;
  }

  const state = (window.sapereTranscriptState ??= {});
  const rows = document.querySelectorAll(
    "transcript-segment-view-model, ytd-transcript-segment-renderer",
  );
  if (rows.length) {
    if (rows.length > 30000) return { status: "too_large" };
    const segments = [];
    let size = 0;
    for (const row of rows) {
      const text = row.querySelector("[role='text'], .segment-text")?.textContent.trim();
      const timestamp = row.querySelector(
        ".ytwTranscriptSegmentViewModelTimestamp, .segment-timestamp",
      )?.textContent.trim();
      if (!text) continue;
      if (!timestamp || !/^(?:\d+:)?\d+:\d{2}$/.test(timestamp)) return pending;
      const start_secs = timestamp.split(":").reduce((total, part) => total * 60 + Number(part), 0);
      size += text.length;
      if (size > 4 * 1024 * 1024) return { status: "too_large" };
      segments.push({ start_secs, text });
    }
    if (segments.length) return { status: "ready", segments };
  }

  const button = document.querySelector("ytd-video-description-transcript-section-renderer button");
  if (button && !state.clicked) {
    state.clicked = true;
    button.click();
    return pending;
  }

  const player = window.ytInitialPlayerResponse;
  const tracks = player?.captions?.playerCaptionsTracklistRenderer?.captionTracks;
  const hasTranscriptPanel = window.ytInitialData?.engagementPanels?.some(({ engagementPanelSectionListRenderer: panel }) =>
    panel?.targetId?.includes("transcript"),
  );
  if (document.readyState === "complete" && player?.videoDetails?.videoId === videoId &&
      player?.playabilityStatus?.status === "OK" && window.ytInitialData &&
      !button && !state.clicked && !hasTranscriptPanel && !tracks?.length) {
    return { status: "missing" };
  }

  return pending;
}
