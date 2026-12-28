(function () {
  "use strict";

  var REPO = "Pruthiraj2007/LiteLink";
  var API_LATEST = "https://api.github.com/repos/" + REPO + "/releases/latest";
  var RELEASES_LATEST_URL = "https://github.com/" + REPO + "/releases/latest";

  var VERIFY_SNIPPETS = {
    unix: "sha256sum -c SHA256SUMS.txt --ignore-missing",
    ps: "Get-FileHash .\\LiteLink-v*-Windows-x64-Setup.exe -Algorithm SHA256\nGet-Content .\\SHA256SUMS.txt"
  };

  function formatBytes(bytes) {
    if (!Number.isFinite(bytes) || bytes <= 0) return "";
    var units = ["B", "KB", "MB", "GB"];
    var idx = 0;
    var val = bytes;
    while (val >= 1024 && idx < units.length - 1) {
      val /= 1024;
      idx++;
    }
    return idx === 0 ? val + " B" : val.toFixed(1) + " " + units[idx];
  }

  function detectOS() {
    var ua = (navigator.userAgent || "").toLowerCase();
    var platform = (
      (navigator.userAgentData && navigator.userAgentData.platform) ||
      navigator.platform ||
      ""
    ).toLowerCase();

    if (ua.indexOf("android") !== -1) return "android";
    if (platform.indexOf("win") !== -1 || ua.indexOf("windows") !== -1) return "windows";
    if (platform.indexOf("linux") !== -1 || ua.indexOf("linux") !== -1 || ua.indexOf("x11") !== -1) return "linux";
    return "unknown";
  }

  function updateThemeUI(theme) {
    document.documentElement.setAttribute("data-theme", theme);
    var label = document.getElementById("theme-label");
    var icon = document.getElementById("theme-icon");
    if (label) label.textContent = theme === "dark" ? "Light" : "Dark";
    if (icon) {
      if (theme === "dark") {
        icon.innerHTML =
          '<circle cx="12" cy="12" r="4"></circle>' +
          '<path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"></path>';
      } else {
        icon.innerHTML =
          '<path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"></path>';
      }
    }
  }

  function initThemeToggle() {
    var btn = document.getElementById("theme-toggle");
    var current = document.documentElement.getAttribute("data-theme") || "dark";
    updateThemeUI(current);
    if (!btn) return;
    btn.addEventListener("click", function () {
      var next = document.documentElement.getAttribute("data-theme") === "dark" ? "light" : "dark";
      updateThemeUI(next);
      try {
        localStorage.setItem("litelink-theme", next);
      } catch (e) {}
    });
  }

  function initCopyButtons() {
    document.querySelectorAll("[data-copy-target]").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var target = document.getElementById(btn.getAttribute("data-copy-target"));
        if (!target) return;
        var text = target.textContent || "";
        var orig = btn.textContent;
        var done = function () {
          btn.textContent = "Copied";
          setTimeout(function () {
            btn.textContent = orig;
          }, 1600);
        };
        if (navigator.clipboard && navigator.clipboard.writeText) {
          navigator.clipboard.writeText(text).then(done).catch(function () {});
        } else {
          var ta = document.createElement("textarea");
          ta.value = text;
          ta.className = "sr-only";
          document.body.appendChild(ta);
          ta.select();
          try {
            document.execCommand("copy");
            done();
          } catch (e) {}
          document.body.removeChild(ta);
        }
      });
    });
  }

  function initVerifyTabs() {
    var snippet = document.getElementById("verify-snippet");
    document.querySelectorAll("[data-shell]").forEach(function (tab) {
      tab.addEventListener("click", function () {
        var shell = tab.getAttribute("data-shell");
        document.querySelectorAll("[data-shell]").forEach(function (other) {
          var active = other === tab;
          other.classList.toggle("active", active);
          other.setAttribute("aria-selected", active ? "true" : "false");
        });
        if (snippet && VERIFY_SNIPPETS[shell]) {
          snippet.textContent = VERIFY_SNIPPETS[shell];
        }
      });
    });
  }

  var OS_CONFIG = {
    windows: {
      cardId: "card-windows",
      ctaLabel: "Download for Windows",
      ctaFallback: "dl-win-setup",
      hint: "Detected Windows — Setup Wizard (.exe) is highlighted below."
    },
    linux: {
      cardId: "card-linux",
      ctaLabel: "Download for Linux",
      ctaFallback: "dl-linux-run",
      hint: "Detected Linux — Universal .run installer is highlighted below (also .deb & .tar.gz)."
    },
    android: {
      cardId: "card-android",
      ctaLabel: "Download Android APK",
      ctaFallback: "dl-android-arm64",
      hint: "Detected Android — arm64-v8a APK is highlighted below."
    }
  };

  function applyOSHighlight(os) {
    var cfg = OS_CONFIG[os];
    var hint = document.getElementById("os-hint");
    var cta = document.getElementById("primary-cta");
    if (!cfg) {
      if (hint) hint.textContent = "Choose Windows, Linux, or Android below to get started.";
      return;
    }

    var card = document.getElementById(cfg.cardId);
    if (card) {
      card.classList.add("recommended");
      var badge = card.querySelector(".rec-badge");
      if (badge) badge.hidden = false;
    }

    if (hint) hint.textContent = cfg.hint;
    if (cta) {
      cta.textContent = cfg.ctaLabel;
      var targetLink = document.getElementById(cfg.ctaFallback);
      if (targetLink && targetLink.getAttribute("href")) {
        cta.setAttribute("href", targetLink.getAttribute("href"));
      }
    }
  }

  function findAsset(assets, predicate) {
    if (!Array.isArray(assets)) return null;
    for (var i = 0; i < assets.length; i++) {
      if (predicate((assets[i].name || "").toLowerCase(), assets[i])) {
        return assets[i];
      }
    }
    return null;
  }

  function bindAsset(linkId, metaId, asset, fallbackNote) {
    var link = document.getElementById(linkId);
    var meta = document.getElementById(metaId);
    if (!asset || !asset.browser_download_url) return;
    if (link) link.setAttribute("href", asset.browser_download_url);
    if (meta) {
      var size = formatBytes(asset.size);
      meta.textContent = size ? size + " • " + fallbackNote : fallbackNote;
    }
  }

  function applyRelease(data, detectedOS) {
    if (!data || !data.tag_name) return;
    var tag = data.tag_name;
    var tagEl = document.getElementById("release-tag");
    var dateEl = document.getElementById("release-date");
    var statusEl = document.getElementById("release-status-text");

    if (tagEl) tagEl.textContent = tag;
    if (dateEl && data.published_at) {
      try {
        var d = new Date(data.published_at);
        dateEl.textContent = "• " + d.toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
      } catch (e) {}
    }

    var assets = data.assets || [];

    var winSetup = findAsset(assets, function (n) { return n.indexOf("windows") !== -1 && n.endsWith("setup.exe"); });
    var winZip = findAsset(assets, function (n) { return n.indexOf("windows") !== -1 && n.endsWith(".zip"); });
    var linuxRun = findAsset(assets, function (n) { return n.indexOf("linux") !== -1 && n.endsWith(".run"); });
    var linuxDeb = findAsset(assets, function (n) { return n.endsWith(".deb"); });
    var linuxTar = findAsset(assets, function (n) { return n.indexOf("linux") !== -1 && n.endsWith(".tar.gz"); });
    var apkArm64 = findAsset(assets, function (n) { return n.indexOf("arm64") !== -1 && n.endsWith(".apk"); });
    var apkUniversal = findAsset(assets, function (n) { return n.indexOf("universal") !== -1 && n.endsWith(".apk"); });
    var shaFile = findAsset(assets, function (n) { return n === "sha256sums.txt"; });

    bindAsset("dl-win-setup", "meta-win-setup", winSetup, "Inno Setup 6 • Recommended");
    bindAsset("dl-win-zip", "meta-win-zip", winZip, "No install required • Includes install.ps1");
    bindAsset("dl-linux-run", "meta-linux-run", linuxRun, "Interactive setup • Any distro");
    bindAsset("dl-linux-deb", "meta-linux-deb", linuxDeb, "Ubuntu, Debian, Pop!_OS, Mint");
    bindAsset("dl-linux-tar", "meta-linux-tar", linuxTar, "Fedora, Arch, custom setups");
    bindAsset("dl-android-arm64", "meta-android-arm64", apkArm64, "Smaller download • Most modern phones");
    bindAsset("dl-android-universal", "meta-android-universal", apkUniversal, "All ABIs");

    var shaLink = document.getElementById("sha-link");
    if (shaLink && shaFile && shaFile.browser_download_url) {
      shaLink.setAttribute("href", shaFile.browser_download_url);
      shaLink.textContent = "Download SHA256SUMS.txt (" + tag + ") ↗";
    }

    var cta = document.getElementById("primary-cta");
    var osCfg = OS_CONFIG[detectedOS];
    if (cta && osCfg) {
      var target = document.getElementById(osCfg.ctaFallback);
      if (target && target.getAttribute("href")) {
        cta.setAttribute("href", target.getAttribute("href"));
      }
    }

    if (statusEl) {
      statusEl.textContent = "Showing live assets from GitHub Release " + tag + " (" + assets.length + " files).";
    }
  }

  function loadLatestRelease(detectedOS) {
    var statusEl = document.getElementById("release-status-text");
    var controller = typeof AbortController === "function" ? new AbortController() : null;
    var timer = controller ? setTimeout(function () { controller.abort(); }, 7000) : null;

    fetch(API_LATEST, {
      headers: { Accept: "application/vnd.github+json" },
      signal: controller ? controller.signal : undefined
    })
      .then(function (res) {
        if (!res.ok) throw new Error("HTTP " + res.status);
        return res.json();
      })
      .then(function (data) {
        applyRelease(data, detectedOS);
      })
      .catch(function () {
        if (statusEl) {
          statusEl.innerHTML =
            'Live release lookup unavailable right now — buttons link directly to <a href="' +
            RELEASES_LATEST_URL +
            '" target="_blank" rel="noopener noreferrer">GitHub Releases (latest)</a>.';
        }
      })
      .finally(function () {
        if (timer) clearTimeout(timer);
      });
  }

  var detectedOS = detectOS();
  initThemeToggle();
  initCopyButtons();
  initVerifyTabs();
  applyOSHighlight(detectedOS);
  loadLatestRelease(detectedOS);
})();
