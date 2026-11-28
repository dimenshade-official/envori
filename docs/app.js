(function () {
  "use strict";

  var REPO_API = "https://api.github.com/repos/dimenshade-official/envori";
  var RELEASE_BASE = "https://github.com/dimenshade-official/envori/releases/latest/download/";

  var I18N = {
    en: {
      skip: "Skip to content",
      menuBtn: "Menu",
      navHome: "Home",
      navDownloads: "Downloads",
      switchToLight: "Switch to light theme",
      switchToDark: "Switch to dark theme",
      starLabel: "Star",
      heroMetaOss: "MIT Open Source",
      heroMetaLocal: "Zero Cloud",
      heroTitle: "Pack, encrypt & restore .env files cleanly across machines.",
      heroSubtitle:
        "Native Rust & Slint utility for Windows, macOS, and Linux. Masks secrets by default, supports AES-256 encrypted archives, previews exact diffs, and backs up files before overwrite.",
      heroDownloadDefault: "Download v1.0.0",
      heroAllPlatforms: "All platforms",
      tabPack: "Pack & Filter",
      tabAes: "AES-256 Lock",
      tabDiff: "Value Diff",
      tabLive: "Thai UI & Tools",
      capPack:
        "Filter nested repositories by folder, extension, or variable key name while keeping raw secret values masked.",
      capAes:
        "Encrypt archives with standard WinZip AE-2 AES-256 and unlock them inline inside Restore — free for everyone.",
      capDiff:
        "Inspect exact column changes between local disk files and your archive, with automatic rollback backups before overwrite.",
      capLive:
        "Instant English & Thai UI with native dark/light themes, real-time filesystem sync, and headless --software mode.",
      p1Title: "Mask & Search Safely",
      p1Body:
        "Detects tokens, keys, and credential URLs automatically. Key-only search lets you find variables without exposing secrets.",
      p2Title: "AES-256 & Auto-Backup",
      p2Body:
        "All Pro security capabilities included free: AE-2 AES-256 zip locking and automatic rollback snapshots into .envori-backups.",
      p3Title: "Zero Telemetry",
      p3Body:
        "Static Rust binary with no background network calls, scanned by Trivy, Gitleaks, cargo-audit, and Sigstore Provenance.",
      dlTitle: "Downloads",
      dlSub:
        "Native binaries compiled by GitHub Actions with SHA-256 checksums and build provenance.",
      statStarsLabel: "GitHub Stars",
      statDownloadsLabel: "Downloads",
      statReleaseLabel: "Release",
      dlWinDesc:
        "Inno Setup wizard (no admin required) or standalone portable archive.",
      dlWinBtn: "Installer (.exe)",
      dlWinPort: "Portable (.zip)",
      dlMacDesc:
        "Universal binary for Apple Silicon & Intel, ad-hoc signed with codesign.",
      dlMacBtn: "Universal (.dmg)",
      dlMacZip: "App Bundle (.zip)",
      dlLinuxDesc:
        "Wayland & X11 desktop integration with Debian package or tarball.",
      dlLinuxDeb: "Debian (.deb)",
      dlLinuxTar: "Archive (.tar.gz)",
      verifySummary: "Build provenance verification & macOS Gatekeeper note",
      verifySub:
        "Every binary includes free GitHub Sigstore build provenance and SHA256SUMS.txt. Because macOS builds use zero-cost ad-hoc signing instead of a paid $99/yr Apple Developer ID, verify the checksum and clear quarantine on first launch if prompted:",
      allReleasesLink: "All Releases"
    },
    th: {
      skip: "ข้ามไปยังเนื้อหา",
      menuBtn: "เมนู",
      navHome: "หน้าแรก",
      navDownloads: "ดาวน์โหลด",
      switchToLight: "สลับเป็นโหมดสว่าง",
      switchToDark: "สลับเป็นโหมดมืด",
      starLabel: "ดาว",
      heroMetaOss: "MIT Open Source",
      heroMetaLocal: "ไร้คลาวด์",
      heroTitle: "แพ็ก เข้ารหัส และคืนค่า .env สะอาดปลอดภัยทุกเครื่อง",
      heroSubtitle:
        "พัฒนาด้วย Rust และ Slint สำหรับ Windows, macOS และ Linux ซ่อนความลับเป็นค่าเริ่มต้น เข้ารหัสซิป AES-256 ดูจุดต่างระดับตัวอักษร และสำรองไฟล์เดิมก่อนเขียนทับฟรีทั้งหมด",
      heroDownloadDefault: "ดาวน์โหลด v1.0.0",
      heroAllPlatforms: "ดูทุกแพลตฟอร์ม",
      tabPack: "แพ็กและกรอง",
      tabAes: "เข้ารหัส AES-256",
      tabDiff: "เทียบจุดต่าง",
      tabLive: "ภาษาไทยและตั้งค่า",
      capPack:
        "กรองหลายร้อยไฟล์ตามโฟลเดอร์ นามสกุล หรือชื่อตัวแปร โดยไม่เปิดเผยค่าความลับจริงบนหน้าจอ",
      capAes:
        "เข้ารหัสไฟล์ .zip ด้วย WinZip AE-2 AES-256 และปลดล็อกในหน้า Restore ได้ทันที — ใช้ฟรีครบทุกฟีเจอร์",
      capDiff:
        "เปรียบเทียบค่าที่เปลี่ยนระดับคอลัมน์กับไฟล์บนเครื่อง พร้อมสร้างไฟล์สำรองอัตโนมัติใน .envori-backups ก่อนเขียนทับ",
      capLive:
        "สลับภาษา อังกฤษ / ไทย และธีมมืด/สว่างได้ทันที พร้อมซิงค์ไฟล์เรียลไทม์และโหมด --software สำหรับเซิร์ฟเวอร์",
      p1Title: "ซ่อนค่าความลับอัตโนมัติ",
      p1Body:
        "ตรวจจับ Token, Secret, Password และ URL ในตัวแปรอัตโนมัติ พร้อมค้นหาเฉพาะชื่อ key เพื่อความปลอดภัยสูงสุด",
      p2Title: "AES-256 และ Auto-Backup ฟรี",
      p2Body:
        "ปลดล็อกฟีเจอร์ความปลอดภัยระดับ Pro ทั้งหมดให้ใช้ฟรี ทั้งเข้ารหัสซิป AES-256 และสำรองไฟล์เดิมอัตโนมัติ",
      p3Title: "ไม่ส่งข้อมูลออกเน็ต",
      p3Body:
        "ทำงานแบบ Offline 100% ตรวจสอบด้วย Trivy, Gitleaks, cargo-audit และมี Sigstore Provenance รับรอง",
      dlTitle: "ดาวน์โหลด",
      dlSub:
        "คอมไพล์จาก GitHub Actions ครบทุก OS พร้อมไฟล์เช็กแฮช SHA-256 และ Build Provenance",
      statStarsLabel: "ดาวบน GitHub",
      statDownloadsLabel: "ยอดดาวน์โหลด",
      statReleaseLabel: "เวอร์ชัน",
      dlWinDesc:
        "ตัวติดตั้ง Inno Setup (ไม่ต้องใช้สิทธิ์ Admin) หรือไฟล์พกพา Portable .zip",
      dlWinBtn: "ตัวติดตั้ง (.exe)",
      dlWinPort: "ไฟล์พกพา (.zip)",
      dlMacDesc:
        "Universal Binary สำหรับ Apple Silicon และ Intel พร้อมเซ็น ad-hoc codesign",
      dlMacBtn: "Universal (.dmg)",
      dlMacZip: "App Bundle (.zip)",
      dlLinuxDesc:
        "รองรับ Wayland และ X11 ในรูปแบบแพ็กเกจ .deb หรือ .tar.gz",
      dlLinuxDeb: "แพ็กเกจ (.deb)",
      dlLinuxTar: "ไฟล์ (.tar.gz)",
      verifySummary: "วิธีตรวจสอบ Build Provenance และหมายเหตุ macOS Gatekeeper",
      verifySub:
        "ไฟล์ติดตั้งทุกชิ้นมี GitHub Sigstore Provenance และ SHA256SUMS.txt ครบ สำหรับ macOS ที่ใช้การเซ็นฟรีแบบ ad-hoc (ไม่มีค่าใบเซอร์ $99/ปี) ให้ตรวจสอบแฮชแล้วรันคำสั่งด้านล่างเมื่อเปิดครั้งแรก:",
      allReleasesLink: "เวอร์ชันทั้งหมด"
    }
  };

  var osInfo = detectPlatform();
  var currentLang = "en";
  var mql = window.matchMedia("(prefers-color-scheme: dark)");

  function detectPlatform() {
    var uaData = navigator.userAgentData && navigator.userAgentData.platform
      ? navigator.userAgentData.platform.toLowerCase()
      : "";
    var ua = (navigator.userAgent || "").toLowerCase();
    var p = (navigator.platform || "").toLowerCase();
    if (uaData.indexOf("mac") !== -1 || p.indexOf("mac") !== -1 || ua.indexOf("mac os") !== -1) {
      return {
        href: RELEASE_BASE + "Envori-macos-universal.dmg",
        en: "Download for macOS",
        th: "ดาวน์โหลดสำหรับ macOS"
      };
    }
    if (uaData.indexOf("win") !== -1 || p.indexOf("win") !== -1 || ua.indexOf("windows") !== -1) {
      return {
        href: RELEASE_BASE + "Envori-Setup-windows-x86_64.exe",
        en: "Download for Windows",
        th: "ดาวน์โหลดสำหรับ Windows"
      };
    }
    if (uaData.indexOf("linux") !== -1 || p.indexOf("linux") !== -1 || ua.indexOf("x11") !== -1) {
      return {
        href: RELEASE_BASE + "envori_1.0.0_amd64.deb",
        en: "Download for Linux",
        th: "ดาวน์โหลดสำหรับ Linux"
      };
    }
    return {
      href: "#downloads",
      en: "Download v1.0.0",
      th: "ดาวน์โหลด v1.0.0"
    };
  }

  function effectiveTheme() {
    try {
      var saved = localStorage.getItem("envori-theme");
      if (saved === "light" || saved === "dark") return saved;
    } catch (_) {}
    return mql.matches ? "dark" : "light";
  }

  function syncThemeScreenshots() {
    var darkActive = effectiveTheme() === "dark";
    var base = darkActive ? "assets/03_pack_dark" : "assets/05_pack_light";
    var pairs = [
      ["hero-source-webp", "hero-img"],
      ["tab-pack-webp", "tab-pack-img"]
    ];
    for (var i = 0; i < pairs.length; i++) {
      var wEl = document.getElementById(pairs[i][0]);
      var iEl = document.getElementById(pairs[i][1]);
      if (wEl && iEl) {
        wEl.setAttribute("srcset", base + "-780w.webp 780w, " + base + ".webp 1040w");
        iEl.setAttribute("src", base + ".png");
      }
    }
  }

  // Two-state toggle following MWG dark-mode-toggle rules:
  // store override only when it differs from OS default, remove when it matches OS.
  function toggleTheme() {
    var target = effectiveTheme() === "dark" ? "light" : "dark";
    var osTheme = mql.matches ? "dark" : "light";
    var meta = document.querySelector('meta[name="color-scheme"]');

    if (target === osTheme) {
      if (meta) meta.setAttribute("content", "light dark");
      try { localStorage.removeItem("envori-theme"); } catch (_) {}
    } else {
      if (meta) meta.setAttribute("content", target);
      try { localStorage.setItem("envori-theme", target); } catch (_) {}
    }
    syncThemeScreenshots();
  }

  function applyLanguage(lang) {
    currentLang = lang === "th" ? "th" : "en";
    document.documentElement.setAttribute("lang", currentLang);
    var dict = I18N[currentLang];
    var nodes = document.querySelectorAll("[data-i18n]");
    for (var i = 0; i < nodes.length; i++) {
      var key = nodes[i].getAttribute("data-i18n");
      if (dict[key]) {
        nodes[i].textContent = dict[key];
      }
    }
    var primaryBtn = document.getElementById("primary-download-btn");
    var primaryLabel = document.getElementById("primary-download-label");
    if (primaryBtn && primaryLabel) {
      primaryBtn.setAttribute("href", osInfo.href);
      primaryLabel.textContent = currentLang === "th" ? osInfo.th : osInfo.en;
    }
    var langBtn = document.getElementById("lang-toggle");
    if (langBtn) {
      langBtn.textContent = currentLang === "th" ? "TH" : "EN";
    }
  }

  function initNavbar() {
    var header = document.getElementById("site-header");
    if (!header) return;
    var inner = header.querySelector(".header-inner");
    var menu = document.getElementById("site-menu");
    if (!inner || !menu) return;

    var lastWideWidth = 0;
    function measureNav() {
      var wasOpen = false;
      try { wasOpen = menu.matches(":popover-open"); } catch (_) {}
      var currentWide = header.classList.contains("is-wide");
      if (!currentWide && inner.clientWidth <= lastWideWidth && lastWideWidth > 0) {
        return;
      }

      header.classList.add("is-measuring", "is-wide");
      menu.removeAttribute("popover");
      var fits = inner.scrollWidth <= inner.clientWidth;

      if (fits) {
        lastWideWidth = 0;
      } else {
        lastWideWidth = inner.clientWidth;
        header.classList.remove("is-wide");
        menu.setAttribute("popover", "auto");
        if (wasOpen && typeof menu.showPopover === "function") {
          try { menu.showPopover(); } catch (_) {}
        }
      }

      requestAnimationFrame(function () {
        header.classList.remove("is-measuring");
      });
    }

    if (typeof ResizeObserver === "function") {
      var ro = new ResizeObserver(measureNav);
      ro.observe(header);
      ro.observe(menu);
    }
    window.addEventListener("resize", measureNav, { passive: true });
    measureNav();

    menu.addEventListener("click", function (ev) {
      var link = ev.target.closest("a[data-nav-link]");
      if (!link) return;
      var links = menu.querySelectorAll("a[data-nav-link]");
      for (var i = 0; i < links.length; i++) {
        links[i].removeAttribute("aria-current");
      }
      link.setAttribute("aria-current", "page");
      if (!header.classList.contains("is-wide") && typeof menu.hidePopover === "function") {
        try { menu.hidePopover(); } catch (_) {}
      }
    });

    // Active section indicator while scrolling between Home and Downloads
    if ("IntersectionObserver" in window) {
      var dlSection = document.getElementById("downloads");
      var homeLink = menu.querySelector('a[data-nav-link="home"]');
      var dlLink = menu.querySelector('a[data-nav-link="downloads"]');
      if (dlSection && homeLink && dlLink) {
        var io = new IntersectionObserver(function (entries) {
          var inDl = entries[0] && entries[0].isIntersecting;
          if (inDl) {
            homeLink.removeAttribute("aria-current");
            dlLink.setAttribute("aria-current", "page");
          } else {
            dlLink.removeAttribute("aria-current");
            homeLink.setAttribute("aria-current", "page");
          }
        }, { threshold: 0.25 });
        io.observe(dlSection);
      }
    }

    // Fallback for browsers without CSS scroll-state container queries
    if (!CSS.supports("container-type", "scroll-state")) {
      var lastY = window.scrollY;
      window.addEventListener("scroll", function () {
        var maxY = Math.max(0, document.documentElement.scrollHeight - window.innerHeight);
        var y = Math.max(0, Math.min(window.scrollY, maxY));
        if (y === lastY) return;
        header.classList.toggle("is-hidden", y > lastY && y > header.offsetHeight);
        lastY = y;
      }, { passive: true });
    }
  }

  function initTabs() {
    var tablist = document.querySelector('[role="tablist"]');
    if (!tablist) return;
    var tabs = Array.prototype.slice.call(tablist.querySelectorAll('[role="tab"]'));

    function activateTab(tab, moveFocus) {
      for (var i = 0; i < tabs.length; i++) {
        var isTarget = tabs[i] === tab;
        tabs[i].setAttribute("aria-selected", isTarget ? "true" : "false");
        tabs[i].setAttribute("tabindex", isTarget ? "0" : "-1");
        var panelId = tabs[i].getAttribute("aria-controls");
        var panel = panelId ? document.getElementById(panelId) : null;
        if (panel) panel.hidden = !isTarget;
      }
      if (moveFocus) tab.focus();
    }

    tablist.addEventListener("click", function (ev) {
      var btn = ev.target.closest('[role="tab"]');
      if (btn) activateTab(btn, false);
    });

    tablist.addEventListener("keydown", function (ev) {
      var cur = tabs.indexOf(document.activeElement);
      if (cur === -1) return;
      var next = null;
      if (ev.key === "ArrowRight") next = tabs[(cur + 1) % tabs.length];
      else if (ev.key === "ArrowLeft") next = tabs[(cur - 1 + tabs.length) % tabs.length];
      else if (ev.key === "Home") next = tabs[0];
      else if (ev.key === "End") next = tabs[tabs.length - 1];
      if (next) {
        ev.preventDefault();
        activateTab(next, true);
      }
    });
  }

  function formatCompact(n) {
    if (typeof n !== "number" || !isFinite(n)) return "0";
    if (n >= 1000) return (n / 1000).toFixed(1).replace(/\.0$/, "") + "k";
    return String(n);
  }

  function fetchGitHubStats() {
    if (typeof fetch !== "function") return;
    var opts = { headers: { Accept: "application/vnd.github+json" } };

    fetch(REPO_API, opts)
      .then(function (r) { return r.ok ? r.json() : null; })
      .then(function (repo) {
        if (!repo || typeof repo.stargazers_count !== "number") return;
        var starNodes = document.querySelectorAll("[data-gh-stars]");
        var formatted = formatCompact(repo.stargazers_count);
        for (var i = 0; i < starNodes.length; i++) {
          starNodes[i].textContent = formatted;
        }
      })
      .catch(function () {});

    fetch(REPO_API + "/releases", opts)
      .then(function (r) { return r.ok ? r.json() : null; })
      .then(function (releases) {
        if (!Array.isArray(releases) || releases.length === 0) return;
        var totalDl = 0;
        for (var i = 0; i < releases.length; i++) {
          var assets = releases[i].assets || [];
          for (var j = 0; j < assets.length; j++) {
            totalDl += Number(assets[j].download_count || 0);
          }
        }
        var dlEl = document.getElementById("gh-downloads");
        if (dlEl) dlEl.textContent = formatCompact(totalDl);

        var latestTag = releases[0] && releases[0].tag_name;
        if (latestTag) {
          var verNodes = document.querySelectorAll("[data-gh-version]");
          for (var k = 0; k < verNodes.length; k++) {
            verNodes[k].textContent = latestTag;
          }
        }

        var latestAssets = (releases[0] && releases[0].assets) || [];
        for (var m = 0; m < latestAssets.length; m++) {
          var a = latestAssets[m];
          if (a && a.name && a.name.slice(-4) === ".deb" && a.browser_download_url) {
            var debLink = document.querySelector('#linux-card a[data-i18n="dlLinuxDeb"]');
            if (debLink) debLink.setAttribute("href", a.browser_download_url);
            break;
          }
        }
      })
      .catch(function () {});
  }

  function init() {
    syncThemeScreenshots();

    var themeBtn = document.getElementById("theme-toggle");
    if (themeBtn) themeBtn.addEventListener("click", toggleTheme);

    mql.addEventListener("change", syncThemeScreenshots);
    window.addEventListener("storage", function (ev) {
      if (ev.key === "envori-theme") {
        var meta = document.querySelector('meta[name="color-scheme"]');
        var v = ev.newValue;
        if (meta) meta.setAttribute("content", (v === "light" || v === "dark") ? v : "light dark");
        syncThemeScreenshots();
      }
    });

    var langBtn = document.getElementById("lang-toggle");
    if (langBtn) {
      langBtn.addEventListener("click", function () {
        applyLanguage(currentLang === "en" ? "th" : "en");
      });
    }

    initNavbar();
    applyLanguage("en");
    initTabs();
    fetchGitHubStats();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
