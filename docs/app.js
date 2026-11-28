(function () {
  "use strict";

  var REPO_API = "https://api.github.com/repos/dimenshade-official/envori";
  var RELEASE_BASE = "https://github.com/dimenshade-official/envori/releases/latest/download/";

  var OS_ICONS = {
    win: '<svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor"><path d="M3 4.5l8.5-1.2v8.2H3V4.5zm9.5-1.3L21 2v9.5h-8.5V3.2zM3 12.5h8.5v8.2L3 19.5v-7zm9.5 0H21V22l-8.5-1.2v-8.3z"/></svg>',
    mac: '<svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor"><path d="M16.365 1.43c0 1.14-.493 2.27-1.177 3.08-.744.9-1.99 1.57-2.987 1.57-.12 0-.23-.02-.3-.03-.01-.06-.04-.22-.04-.39 0-1.15.572-2.27 1.206-2.98.804-.94 2.142-1.64 3.248-1.68.03.13.05.28.05.43zm4.565 15.71c-.03.07-.463 1.58-1.518 3.12-.945 1.34-1.94 2.71-3.43 2.71-1.517 0-1.9-.88-3.63-.88-1.698 0-2.302.91-3.67.91-1.377 0-2.332-1.26-3.428-2.8-1.287-1.82-2.323-4.63-2.323-7.28 0-4.28 2.797-6.55 5.552-6.55 1.448 0 2.675.95 3.6.95.865 0 2.222-1.01 3.902-1.01.613 0 2.886.06 4.374 2.19-.13.09-2.383 1.37-2.383 4.19 0 3.26 2.854 4.42 2.955 4.45z"/></svg>',
    linux: '<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>'
  };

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
      heroMetaAuthor: "by Voraprot Seesod",
      heroTitle: "Keep every .env file safe, diffed, and portable.",
      heroSubtitle:
        "Native Rust & Slint utility for Windows, macOS, and Linux. Masks secrets by default, encrypts archives with AES-256, snapshots files before overwrite, and updates cleanly in-app.",
      heroDownloadDefault: "Download v1.1.0",
      heroAllPlatforms: "All platforms →",
      tabPack: "Pack & Filter",
      tabAes: "AES-256 Lock",
      tabDiff: "Value Diff",
      tabLive: "Thai UI & Tools",
      stageNote: "100% local execution · zero telemetry",
      capPack:
        "Scan monorepos, search keys without exposing raw secrets, and copy ready-to-paste .zip archives.",
      capAes:
        "Protect .env bundles with standard WinZip AE-2 AES-256 encryption and unlock inline in Restore.",
      capDiff:
        "Compare archive values against files on disk character-by-character before overwriting.",
      capLive:
        "Instant English & Thai switch, real-time FS watchers across OSes, and GPU-free --software mode.",
      demoKicker: "Interactive Masking Preview",
      demoTitle: "Secret heuristics keep keys readable, credentials hidden",
      demoBtnMasked: "Masked",
      demoBtnVisible: "Visible",
      demoBody:
        "Flags secret patterns (*_KEY, *_SECRET, *_TOKEN, credential URLs, high-entropy strings) while leaving non-sensitive config like PORT readable.",
      c2Title: "AES-256 + Auto-Backup",
      c2Body:
        "Standard WinZip AE-2 passphrase locking plus automatic .envori-backups/ zip snapshots before any file is overwritten — unlocked free forever.",
      c3Title: "Local Secrets · In-App Updates",
      c3Body:
        "Your .env values never leave disk. Built-in updater checks GitHub Releases, verifies SHA256SUMS.txt, and restarts cleanly — verified by Trivy and Gitleaks.",
      dlTitle: "Downloads",
      dlSub:
        "Built natively by GitHub Actions runners with SHA-256 checksums and provenance attestations.",
      statStarsLabel: "GitHub Stars",
      statDownloadsLabel: "Downloads",
      statReleaseLabel: "Release",
      recommendedBadge: "Your OS",
      dlWinDesc: "x86_64 · 7.1 MB Inno Setup wizard (no admin) or portable zip.",
      dlWinBtn: "Installer (.exe)",
      dlWinPort: "Portable (.zip)",
      dlMacDesc: "Universal (Apple Silicon + Intel) · 15.0 MB · ad-hoc codesign.",
      dlMacBtn: "Universal (.dmg)",
      dlMacZip: "App Bundle (.zip)",
      dlLinuxDesc: "x86_64 (Wayland / X11) · 7.1 MB Debian package or tarball.",
      dlLinuxDeb: "Debian (.deb)",
      dlLinuxTar: "Archive (.tar.gz)",
      verifySummary: "Build provenance verification & macOS Gatekeeper note",
      verifySub:
        "Every binary ships with SHA256SUMS.txt and free GitHub Sigstore build provenance. Since macOS uses free ad-hoc signing instead of a paid $99/yr Apple Developer ID, verify the artifact and clear quarantine on first launch:",
      allReleasesLink: "All Releases",
      footerAuthor: "Created by Voraprot Seesod",
      footerLicense: "MIT License",
      copied: "Copied",
      copyFailed: "Copy failed"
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
      heroMetaAuthor: "พัฒนาโดย Voraprot Seesod",
      heroTitle: "จัดการไฟล์ .env ให้ปลอดภัย ดูจุดต่าง และพกพาง่าย",
      heroSubtitle:
        "พัฒนาด้วย Rust และ Slint สำหรับ Windows, macOS และ Linux ซ่อนค่าความลับเป็นค่าเริ่มต้น เข้ารหัสซิป AES-256 สำรองไฟล์ก่อนเขียนทับ และอัปเดตได้ในตัวโปรแกรม",
      heroDownloadDefault: "ดาวน์โหลด v1.1.0",
      heroAllPlatforms: "ดูทุกแพลตฟอร์ม →",
      tabPack: "แพ็กและกรอง",
      tabAes: "เข้ารหัส AES-256",
      tabDiff: "เทียบจุดต่าง",
      tabLive: "ภาษาไทยและตั้งค่า",
      stageNote: "ประมวลผลบนเครื่อง 100% · ไม่ส่งข้อมูลออกเน็ต",
      capPack:
        "สแกนหลายร้อยโฟลเดอร์ ค้นหาจากชื่อ key โดยไม่เปิดเผยความลับ และคัดลอกไฟล์ .zip ลงคลิปบอร์ดได้ทันที",
      capAes:
        "เข้ารหัสซิปด้วย WinZip AE-2 AES-256 และปลดล็อกในหน้า Restore ได้ทันที — ใช้ฟรีครบทุกฟีเจอร์",
      capDiff:
        "เปรียบเทียบค่าที่เปลี่ยนระดับคอลัมน์กับไฟล์บนเครื่อง ก่อนกดคืนค่าทับของเดิม",
      capLive:
        "สลับภาษา อังกฤษ / ไทย พร้อมเฝ้าดูไฟล์เรียลไทม์ทุก OS และรองรับโหมด --software บนเซิร์ฟเวอร์",
      demoKicker: "ทดลองระบบซ่อนความลับ",
      demoTitle: "แยกแยะรหัสลับกับค่าตั้งค่าทั่วไปให้อัตโนมัติ",
      demoBtnMasked: "ซ่อนค่าอยู่",
      demoBtnVisible: "แสดงค่า",
      demoBody:
        "ตรวจจับ *_KEY, *_SECRET, *_TOKEN และรหัสใน URL เพื่อปิดบังค่าอัตโนมัติ ขณะที่ค่าอย่าง PORT และ NODE_ENV ยังอ่านง่าย",
      c2Title: "AES-256 และ Auto-Backup ฟรี",
      c2Body:
        "ล็อกไฟล์ซิปด้วยรหัสผ่าน WinZip AE-2 และสร้างไฟล์สำรองย้อนหลังใน .envori-backups/ ก่อนเขียนทับ — แจกฟรีไม่มีค่าใช้จ่าย",
      c3Title: "Zero Telemetry · อัปเดตในตัว",
      c3Body:
        "ข้อมูล .env ไม่เคยออกจากเครื่อง ตัวอัปเดตดึงจาก GitHub Releases และตรวจสอบแฮช SHA256SUMS.txt ก่อนทับไฟล์ — ผ่านสแกน Trivy และ Gitleaks",
      dlTitle: "ดาวน์โหลด",
      dlSub:
        "คอมไพล์จาก GitHub Actions ครบทุก OS พร้อมไฟล์เช็กแฮช SHA-256 และ Build Provenance",
      statStarsLabel: "ดาวบน GitHub",
      statDownloadsLabel: "ยอดดาวน์โหลด",
      statReleaseLabel: "เวอร์ชัน",
      recommendedBadge: "OS ของคุณ",
      dlWinDesc: "x86_64 · 7.1 MB ตัวติดตั้ง Inno Setup (ไม่ต้อง Admin) หรือ Portable .zip",
      dlWinBtn: "ตัวติดตั้ง (.exe)",
      dlWinPort: "ไฟล์พกพา (.zip)",
      dlMacDesc: "Universal (Apple Silicon + Intel) · 15.0 MB · เซ็น ad-hoc codesign",
      dlMacBtn: "Universal (.dmg)",
      dlMacZip: "App Bundle (.zip)",
      dlLinuxDesc: "x86_64 (Wayland / X11) · 7.1 MB แพ็กเกจ .deb หรือ .tar.gz",
      dlLinuxDeb: "Debian (.deb)",
      dlLinuxTar: "ไฟล์ (.tar.gz)",
      verifySummary: "วิธีตรวจสอบ Build Provenance และหมายเหตุ macOS Gatekeeper",
      verifySub:
        "ไฟล์ติดตั้งทุกชิ้นมี SHA256SUMS.txt และ GitHub Sigstore Provenance สำหรับ macOS ที่เซ็นฟรีแบบ ad-hoc (ไม่มีค่าใบเซอร์ $99/ปี) ให้ตรวจสอบแฮชแล้วรันคำสั่งด้านล่างเมื่อเปิดครั้งแรก:",
      allReleasesLink: "เวอร์ชันทั้งหมด",
      footerAuthor: "พัฒนาโดย Voraprot Seesod",
      footerLicense: "MIT License",
      copied: "คัดลอกแล้ว",
      copyFailed: "คัดลอกไม่สำเร็จ"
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
        key: "mac",
        href: RELEASE_BASE + "Envori-macos-universal.dmg",
        en: "Download for macOS (.dmg)",
        th: "ดาวน์โหลดสำหรับ macOS (.dmg)"
      };
    }
    if (uaData.indexOf("win") !== -1 || p.indexOf("win") !== -1 || ua.indexOf("windows") !== -1) {
      return {
        key: "win",
        href: RELEASE_BASE + "Envori-Setup-windows-x86_64.exe",
        en: "Download for Windows (.exe)",
        th: "ดาวน์โหลดสำหรับ Windows (.exe)"
      };
    }
    if (uaData.indexOf("linux") !== -1 || p.indexOf("linux") !== -1 || ua.indexOf("x11") !== -1) {
      return {
        key: "linux",
        href: RELEASE_BASE + "envori_1.1.0_amd64.deb",
        en: "Download for Linux (.deb)",
        th: "ดาวน์โหลดสำหรับ Linux (.deb)"
      };
    }
    return {
      key: "default",
      href: "#downloads",
      en: "Download v1.1.0",
      th: "ดาวน์โหลด v1.1.0"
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
    var wEl = document.getElementById("hero-source-webp");
    var iEl = document.getElementById("hero-img");
    if (wEl && iEl) {
      wEl.setAttribute("srcset", base + "-780w.webp 780w, " + base + ".webp 1040w");
      iEl.setAttribute("src", base + ".png");
    }
  }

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

  function applyOsMatchHighlights() {
    var cards = document.querySelectorAll(".dl-card[data-os]");
    for (var i = 0; i < cards.length; i++) {
      var isMatch = cards[i].getAttribute("data-os") === osInfo.key;
      if (isMatch) cards[i].setAttribute("data-os-match", "true");
      else cards[i].removeAttribute("data-os-match");
    }

    var iconBox = document.getElementById("primary-os-icon");
    if (iconBox) {
      iconBox.innerHTML = OS_ICONS[osInfo.key] || "";
    }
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
    syncMaskSimulatorLabel();
  }

  function syncMaskSimulatorLabel() {
    var btn = document.getElementById("mask-sim-btn");
    if (!btn) return;
    var masked = btn.getAttribute("aria-pressed") !== "false";
    var dict = I18N[currentLang];
    btn.textContent = masked ? dict.demoBtnMasked : dict.demoBtnVisible;
  }

  function initMaskSimulator() {
    var btn = document.getElementById("mask-sim-btn");
    if (!btn) return;
    btn.addEventListener("click", function () {
      var nextMasked = btn.getAttribute("aria-pressed") === "false";
      btn.setAttribute("aria-pressed", nextMasked ? "true" : "false");
      var secrets = document.querySelectorAll(".env-v-secret[data-secret]");
      for (var i = 0; i < secrets.length; i++) {
        if (nextMasked) {
          secrets[i].textContent = "\u2022\u2022\u2022\u2022\u2022\u2022\u2022\u2022\u2022\u2022\u2022\u2022";
          secrets[i].removeAttribute("data-revealed");
        } else {
          secrets[i].textContent = secrets[i].getAttribute("data-secret") || "";
          secrets[i].setAttribute("data-revealed", "true");
        }
      }
      syncMaskSimulatorLabel();
    });
  }

  function initCopyButtons() {
    var timers = new WeakMap();
    var lastMessage = "";

    function report(button, ok) {
      var tip = button.nextElementSibling;
      clearTimeout(timers.get(button));
      button.removeAttribute("data-copied");
      button.removeAttribute("data-failed");
      var dict = I18N[currentLang];
      var message = ok ? dict.copied : dict.copyFailed;
      if (message === lastMessage) message += "\u00A0";
      lastMessage = message;
      if (tip) tip.textContent = "";
      void button.offsetWidth;
      button.setAttribute(ok ? "data-copied" : "data-failed", "");
      requestAnimationFrame(function () {
        if (tip) tip.textContent = message;
      });
      timers.set(button, setTimeout(function () {
        button.removeAttribute("data-copied");
        button.removeAttribute("data-failed");
        if (tip) tip.textContent = "";
      }, 2000));
    }

    function legacyCopy(text) {
      var prev = document.activeElement;
      var field = Object.assign(document.createElement("textarea"), { value: text });
      field.setAttribute("readonly", "");
      field.style.cssText = "position:fixed;inset-block-start:0;opacity:0";
      document.body.append(field);
      field.select();
      try {
        return document.execCommand("copy");
      } finally {
        field.remove();
        if (prev && typeof prev.focus === "function") prev.focus({ preventScroll: true });
      }
    }

    async function copyTarget(button, target) {
      var text = target.matches("input, textarea")
        ? target.value
        : (target.innerText || target.textContent || "").trim();
      if (!text) return;
      try {
        if (navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
          await navigator.clipboard.writeText(text);
          report(button, true);
          return;
        }
      } catch (_) {}
      if (legacyCopy(text)) report(button, true);
      else report(button, false);
    }

    if ("CommandEvent" in window) {
      document.addEventListener("command", function (ev) {
        if (ev.command && ev.command.indexOf("--copy") === 0 && ev.source && ev.target) {
          copyTarget(ev.source, ev.target);
        }
      }, true);
    } else {
      document.addEventListener("click", function (ev) {
        if (ev.defaultPrevented) return;
        var button = ev.target.closest('button[command^="--copy"]');
        if (!button) return;
        var target = document.getElementById(button.getAttribute("commandfor"));
        if (target) copyTarget(button, target);
      });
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
    applyOsMatchHighlights();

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
    initMaskSimulator();
    initCopyButtons();
    fetchGitHubStats();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
