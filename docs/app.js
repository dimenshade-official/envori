(function () {
  "use strict";

  var RELEASE_BASE = "https://github.com/dimenshade-official/envori/releases/latest/download/";

  var I18N = {
    en: {
      skip: "Skip to main content",
      openSourcePill: "MIT Open Source",
      navFeatures: "Features",
      navSecurity: "Security",
      navDownloads: "Downloads",
      themeSystem: "System",
      themeLight: "Light",
      themeDark: "Dark",
      heroBadge: "100% Local & Free / Zero Cloud / AES-256 Encrypted Archives",
      heroTitle: "Pack, Diff, Encrypt & Restore every .env safely across machines.",
      heroSubtitle:
        "Built in Rust & Slint for native speed on Windows, macOS, and Linux. Automatically mask secrets while peeking, lock archives with WinZip AES-256, preview exact character diffs, and snapshot existing files before overwrite.",
      heroDownloadDefault: "Download v1.0.0",
      heroAllPlatforms: "All Platforms & Installers",
      workflowKicker: "Interactive Preview",
      workflowTitle: "Everything needed for local .env lifecycle — free for everyone.",
      workflowSub:
        "Every workflow runs on your hardware with real-time file watching, keyboard-first navigation, and bilingual EN / TH interface.",
      tabPack: "Smart Pack & Key Search",
      tabAes: "AES-256 Encryption",
      tabDiff: "Diff & Auto-Backup",
      tabLive: "Bilingual & Live Sync",
      panelPackBadge: "Monorepo Ready",
      panelPackTitle: "Filter hundreds of .env files without leaking values",
      panelPackDesc:
        "Search by path, folder, or exact variable key name (never scanning raw secret values). Filter by extension (.env, .local, .uat, .dev) or repo dropdowns, and inspect Quick Peek with secret heuristics enabled by default.",
      panelPackPt1: "Skips node_modules, .git, target, dist, build, and .envori-backups",
      panelPackPt2: "Keyboard navigation (Up/Down, Space toggle, Ctrl/Cmd+F search)",
      panelPackPt3: "Generates directory tree map + env_manifest.json inside every .zip",
      panelAesBadge: "Included Free Forever",
      panelAesTitle: "WinZip AE-2 AES-256 archive encryption built straight in",
      panelAesDesc:
        "Supply an optional passphrase in the Pack bar to lock every .env, manifest, and directory map inside an industry-standard AES-256 encrypted zip. Compatible with unzip/7-Zip plus native unlock card inside Envori Restore.",
      panelAesPt1: "PBKDF2 key derivation + HMAC-SHA1 tamper verification per entry",
      panelAesPt2: "Atomic validation: wrong passwords never modify files on disk",
      panelAesPt3: "Includes AES-256 lock indicator on Created & Restore screens",
      panelDiffBadge: "Safe Restore",
      panelDiffTitle: "See exactly what changes and auto-backup before overwrite",
      panelDiffDesc:
        "Compare archive values against target disk files line by line with exact column position and changed substrings highlighted. Toggle Diffs Only or Visible mode at any time, while Auto-backup snapshots overwritten files into .envori-backups automatically.",
      panelDiffPt1: "Filter New Only, Existing Conflicts, or cherry-pick per repository",
      panelDiffPt2: "Path traversal protection blocks unsafe zip entries before read",
      panelDiffPt3: "Timestamped rollback zip created before overwriting conflicts",
      panelLiveBadge: "Realtime Engine",
      panelLiveTitle: "Live filesystem sync, bilingual EN/TH & Tools popover",
      panelLiveDesc:
        "Powered by Windows ReadDirectoryChangesW, macOS FSEvents, and Linux inotify. Edited, deleted, or newly created .env files update live without re-browsing folders, alongside native OS notifications and GPU-optional --software server support.",
      panelLivePt1: "Floating Tools menu for System/Light/Dark, EN/TH, and notifications",
      panelLivePt2: "Copy .zip file directly as OS file drop object (Ctrl+V / Cmd+V)",
      panelLivePt3: "Embedded Kanit, Noto Sans Thai, and JetBrains Mono fonts",
      secKicker: "Zero-Cloud Security Architecture",
      secTitle: "Secrets stay in RAM & local encrypted zip files — never in telemetry.",
      secC1Title: "Smart Secret Masking",
      secC1Body:
        "Automatically flags sensitive keys (*_KEY, *_SECRET, *_TOKEN, DB URLs, high-entropy strings, JWT/sk_live formats) while keeping benign flags like PORT=3000 or NODE_ENV readable.",
      secC1Meta: "Length & key-only diffs never spill values on screen",
      secC2Title: "AES-256 + Path Guard",
      secC2Body:
        "Standard WinZip AE-2 encryption protects .env files, manifest metadata, and directory tree maps. Restore validates all zip paths against directory traversal before writing a single byte.",
      secC2Meta: "Includes Auto-Backup zip snapshot before overwrites",
      secC3Title: "Audited Supply Chain",
      secC3Body:
        "Compiled statically with Rust. Verified in CI with cargo-audit, cargo-deny, Trivy filesystem scans, Gitleaks secret checks, and Sigstore Build Provenance Attestations.",
      secC3Meta: "Zero network sockets, zero analytics, MIT licensed",
      freeTitle: "Every Pro feature unlocked for free. Forever.",
      freeBody:
        "No license keys, no team seat tax, and no cloud account required. AES-256 archive encryption, auto-backup rollback snapshots, character-level diffs, and multi-OS installers are all shipped in open source.",
      freeCta: "Get Envori Free",
      dlKicker: "Downloads & Build Verification",
      dlTitle: "Install on Windows, macOS, or Linux",
      dlSub: "Built natively by GitHub Actions runners with SHA-256 checksums and cryptographic Sigstore provenance.",
      dlWinDesc:
        "Includes per-user Inno Setup wizard (zero UAC admin required) plus standalone portable .exe with --software fallback for Windows Server / RDP.",
      dlWinBtn: "Download Installer (.exe)",
      dlWinPort: "Portable .zip",
      dlMacDesc:
        "Universal binary built for arm64 (M1-M4) and x86_64 Macs inside Envori.app, ad-hoc signed with codesign for zero-cost distribution. Supports Finder reveal & Cmd+F.",
      dlMacBtn: "Download Universal .dmg",
      dlMacZip: "App Bundle .zip",
      dlLinuxDesc:
        "Supports Wayland & X11 with wl-copy/xclip clipboard integration, xdg-open folder reveal, inotify real-time sync, and notify-send alerts.",
      dlLinuxDeb: "Download .deb Package",
      dlLinuxTar: "Portable .tar.gz",
      verifyTitle: "Verify Free Signed Build Provenance & macOS Gatekeeper Note",
      verifySub:
        "Open-source binaries are attested cryptographically via GitHub Sigstore provenance. Because releases use zero-cost ad-hoc signing on macOS (without a paid $99/yr Apple Developer ID) and community signing on Windows, verify the hash or clear quarantine after inspecting:",
      footerLicense: "Released under the MIT License. Built with Rust and"
    },
    th: {
      skip: "ข้ามไปยังเนื้อหาหลัก",
      openSourcePill: "MIT Open Source",
      navFeatures: "ฟีเจอร์",
      navSecurity: "ความปลอดภัย",
      navDownloads: "ดาวน์โหลด",
      themeSystem: "ระบบ",
      themeLight: "สว่าง",
      themeDark: "มืด",
      heroBadge: "ใช้งานออฟไลน์ 100% / ฟรีตลอดชีพ / เข้ารหัส AES-256",
      heroTitle: "แพ็ก ตรวจสอบความต่าง เข้ารหัส และคืนค่า .env ปลอดภัยทุกเครื่อง",
      heroSubtitle:
        "พัฒนาด้วย Rust และ Slint ทำงานเร็วแบบ Native ทั้ง Windows, macOS และ Linux ซ่อนค่าความลับอัตโนมัติ เข้ารหัสซิปด้วย WinZip AES-256 เห็นจุดต่างระดับตัวอักษร พร้อมสำรองไฟล์เดิมก่อนเขียนทับ",
      heroDownloadDefault: "ดาวน์โหลด v1.0.0",
      heroAllPlatforms: "ดูตัวติดตั้งทุกแพลตฟอร์ม",
      workflowKicker: "ตัวอย่างการทำงานจริง",
      workflowTitle: "รวมทุกฟีเจอร์จัดการไฟล์ .env ไว้ครบ ใช้งานฟรี 100%",
      workflowSub:
        "ทำงานบนเครื่องของคุณทั้งหมด ไม่ส่งข้อมูลขึ้นคลาวด์ ซิงค์ไฟล์แบบเรียลไทม์ ควบคุมผ่านคีย์บอร์ดได้เต็มรูปแบบ พร้อมสลับภาษา อังกฤษ / ไทย ได้ทันที",
      tabPack: "แพ็กอัจฉริยะและค้นหา Key",
      tabAes: "เข้ารหัส AES-256",
      tabDiff: "เทียบค่าต่างและสำรองอัตโนมัติ",
      tabLive: "ภาษาไทย/อังกฤษ และ Live Sync",
      panelPackBadge: "รองรับ Monorepo",
      panelPackTitle: "กรองไฟล์ .env นับร้อยไฟล์โดยไม่หลุดรหัสลับ",
      panelPackDesc:
        "ค้นหาจาก path โฟลเดอร์ หรือชื่อ key ภายในไฟล์ได้โดยไม่สแกนค่า secret จริง กรองด้วย Dropdown ตามนามสกุลหรือโฟลเดอร์ พร้อมตัวอย่าง Quick Peek ที่ปิดบังค่าความลับไว้เป็นค่าเริ่มต้น",
      panelPackPt1: "ข้ามโฟลเดอร์ขยะเช่น node_modules, .git, target, dist และ .envori-backups",
      panelPackPt2: "ใช้คีย์บอร์ดได้ครบ (ลูกศรขึ้น/ลง, Space เลือก, Ctrl/Cmd+F ค้นหา)",
      panelPackPt3: "สร้างไฟล์โครงสร้างโฟลเดอร์ README_ENV_PATHS.txt และ manifest ให้ในซิป",
      panelAesBadge: "แจกฟรีไม่ต้องซื้อ Pro",
      panelAesTitle: "เข้ารหัสไฟล์ .zip มาตรฐาน WinZip AE-2 AES-256 ในตัว",
      panelAesDesc:
        "พิมพ์รหัสผ่านในแถบด้านล่างของหน้า Pack เพื่อล็อกไฟล์ .env, manifest และโครงสร้างโฟลเดอร์ทั้งหมด ใช้ได้กับโปรแกรมแตกซิปมาตรฐานและปลดล็อกในหน้า Restore ของ Envori ได้ทันที",
      panelAesPt1: "ใช้ PBKDF2 และตรวจความถูกต้องข้อมูลด้วย HMAC-SHA1 ก่อนคืนค่า",
      panelAesPt2: "ตรวจสอบรหัสผ่านให้ครบก่อนแตะต้องไฟล์บนดิสก์ ปลอดภัยเมื่อใส่รหัสผิด",
      panelAesPt3: "แสดงป้ายสถานะ AES-256 ทั้งหน้าสรุปผลและหน้า Restore",
      panelDiffBadge: "คืนค่าปลอดภัย",
      panelDiffTitle: "เห็นจุดต่างชัดเจน พร้อมสำรองไฟล์เดิมอัตโนมัติก่อนเขียนทับ",
      panelDiffDesc:
        "เทียบค่าจากไฟล์ .zip กับไฟล์บนเครื่องทีละตัวแปร พร้อมระบุตำแหน่งคอลัมน์และข้อความที่เปลี่ยนไป สลับดูเฉพาะจุดต่างหรือดูค่าจริงได้ และสำรองไฟล์เก่าเก็บไว้ใน .envori-backups ให้โดยอัตโนมัติ",
      panelDiffPt1: "เลือกคืนค่าเฉพาะไฟล์ใหม่ ไฟล์ซ้ำ หรือเลือกเป็นรายไฟล์ได้",
      panelDiffPt2: "ป้องกัน Zip Path Traversal ก่อนอ่านไฟล์ทุกครั้ง",
      panelDiffPt3: "สร้างไฟล์สำรองย้อนหลังตามเวลาให้อัตโนมัติเมื่อเลือกเขียนทับ",
      panelLiveBadge: "ซิงค์แบบเรียลไทม์",
      panelLiveTitle: "อัปเดตไฟล์อัตโนมัติ รองรับ EN/TH และป๊อปอัป Tools",
      panelLiveDesc:
        "เชื่อมต่อระบบเฝ้าดูไฟล์ของแต่ละ OS โดยตรง (ReadDirectoryChangesW, FSEvents, inotify) แก้ไขหรือลบไฟล์แล้วหน้าจออัปเดตทันที พร้อมแจ้งเตือนผ่าน OS และโหมด --software สำหรับ Windows Server",
      panelLivePt1: "เมนูตั้งค่าแบบป๊อปอัปสำหรับสลับธีม ภาษา และเปิดปิดแจ้งเตือน OS",
      panelLivePt2: "คัดลอกไฟล์ .zip ลงคลิปบอร์ดเพื่อวางใน Explorer / Finder ได้ทันที",
      panelLivePt3: "ฝังฟอนต์ Kanit, Noto Sans Thai และ JetBrains Mono มาในแอป",
      secKicker: "สถาปัตยกรรมไร้คลาวด์",
      secTitle: "ข้อมูลความลับอยู่แค่ในเครื่องและไฟล์ซิปของคุณ ไม่มี Telemetry",
      secC1Title: "ซ่อนค่าความลับอัตโนมัติ",
      secC1Body:
        "ตรวจจับ key สำคัญ (*_KEY, *_SECRET, *_TOKEN, URL ฐานข้อมูล, Token) และซ่อนค่าด้วยมาสก์ ขณะที่ค่าทั่วไปอย่าง PORT=3000 หรือ NODE_ENV ยังคงอ่านได้สะดวก",
      secC1Meta: "บอกแค่จำนวนตัวอักษรเมื่อเทียบ Diff ในโหมดซ่อนค่า",
      secC2Title: "AES-256 และตัวกัน Path อันตราย",
      secC2Body:
        "เข้ารหัสข้อมูลและรายชื่อไฟล์ด้วย AES-256 AE-2 พร้อมตรวจสอบ relative path ก่อนคืนค่าและสำรองไฟล์เดิมอัตโนมัติก่อนเขียนทับ",
      secC2Meta: "สำรองไฟล์ก่อนเขียนทับทุกครั้งเป็นค่าเริ่มต้น",
      secC3Title: "ตรวจสอบความปลอดภัยใน CI",
      secC3Body:
        "คอมไพล์แบบ Static ด้วย Rust ผ่านการสแกน cargo-audit, cargo-deny, Trivy, Gitleaks และออกใบรับรอง Build Provenance จาก Sigstore",
      secC3Meta: "ไม่มีการเปิด Socket ออกเน็ต ไม่เก็บสถิติ ใช้ลิขสิทธิ์ MIT",
      freeTitle: "ปลดล็อกทุกฟีเจอร์ระดับ Pro ให้ใช้ฟรีตลอดไป",
      freeBody:
        "ไม่ต้องใส่ License Key ไม่คิดค่ารายเดือน ไม่มีลิมิตทีม ทั้งการเข้ารหัสซิป AES-256, Auto-Backup, Diff ระดับตัวอักษร และตัวติดตั้งครบทั้ง 3 ระบบปฏิบัติการ",
      freeCta: "ดาวน์โหลด Envori ฟรี",
      dlKicker: "ดาวน์โหลดและการยืนยันตัวตนไฟล์",
      dlTitle: "ติดตั้งได้ทั้ง Windows, macOS และ Linux",
      dlSub: "คอมไพล์อัตโนมัติบน GitHub Actions พร้อมไฟล์เช็กแฮช SHA-256 และลายเซ็น Provenance",
      dlWinDesc:
        "มีทั้งตัวติดตั้ง Inno Setup แบบไม่ต้องใช้สิทธิ์ Admin และไฟล์ Portable .exe ที่รองรับพารามิเตอร์ --software สำหรับ Windows Server / RDP",
      dlWinBtn: "ดาวน์โหลดตัวติดตั้ง (.exe)",
      dlWinPort: "ไฟล์พกพา Portable .zip",
      dlMacDesc:
        "ไฟล์ Universal ทำงานได้ทั้งชิป Apple Silicon (M1-M4) และ Intel ใน Envori.app เซ็นด้วย ad-hoc codesign พร้อมเปิด Finder และคีย์ลัด Cmd+F",
      dlMacBtn: "ดาวน์โหลด Universal .dmg",
      dlMacZip: "ไฟล์ App Bundle .zip",
      dlLinuxDesc:
        "รองรับทั้ง Wayland และ X11 เชื่อมต่อ wl-copy/xclip, xdg-open, inotify และการแจ้งเตือน notify-send ในตัว",
      dlLinuxDeb: "ดาวน์โหลดแพ็กเกจ .deb",
      dlLinuxTar: "ไฟล์ Portable .tar.gz",
      verifyTitle: "วิธีตรวจสอบความปลอดภัยและหมายเหตุ macOS Gatekeeper (ฟรีไม่มีค่าใบเซอร์)",
      verifySub:
        "ไฟล์ติดตั้งทุกแพลตฟอร์มผ่านการยืนยัน Build Provenance จาก GitHub Sigstore สำหรับ macOS เนื่องจากใช้การเซ็น ad-hoc (เพื่อแจกฟรีโดยไม่เสียค่าใบเซอร์ $99/ปี) หากระบบถามเมื่อเปิดครั้งแรกให้ตรวจ Provenance แล้วรันคำสั่งด้านล่าง:",
      footerLicense: "เผยแพร่ภายใต้สัญญาอนุญาต MIT License พัฒนาด้วย Rust และ"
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
        en: "Download for macOS (.dmg Universal)",
        th: "ดาวน์โหลดสำหรับ macOS (.dmg Universal)"
      };
    }
    if (uaData.indexOf("win") !== -1 || p.indexOf("win") !== -1 || ua.indexOf("windows") !== -1) {
      return {
        key: "win",
        href: RELEASE_BASE + "Envori-Setup-windows-x86_64.exe",
        en: "Download for Windows (.exe Installer)",
        th: "ดาวน์โหลดสำหรับ Windows (.exe)"
      };
    }
    if (uaData.indexOf("linux") !== -1 || p.indexOf("linux") !== -1 || ua.indexOf("x11") !== -1) {
      return {
        key: "linux",
        href: "https://github.com/dimenshade-official/envori/releases/latest",
        en: "Download for Linux (.deb / .tar.gz)",
        th: "ดาวน์โหลดสำหรับ Linux (.deb / .tar.gz)"
      };
    }
    return {
      key: "default",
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

  function syncThemeVisuals(mode) {
    var btns = document.querySelectorAll("[data-theme-btn]");
    for (var i = 0; i < btns.length; i++) {
      var isCurrent = btns[i].getAttribute("data-theme-btn") === mode;
      btns[i].setAttribute("aria-pressed", isCurrent ? "true" : "false");
    }

    var darkActive = effectiveTheme() === "dark";
    var base = darkActive ? "assets/03_pack_dark" : "assets/05_pack_light";
    var pairs = [
      ["hero-source-webp", "hero-img"],
      ["tab-pack-webp", "tab-pack-img"]
    ];
    for (var j = 0; j < pairs.length; j++) {
      var wEl = document.getElementById(pairs[j][0]);
      var iEl = document.getElementById(pairs[j][1]);
      if (wEl && iEl) {
        wEl.setAttribute("srcset", base + "-780w.webp 780w, " + base + ".webp 1040w");
        iEl.setAttribute("src", base + ".png");
      }
    }
  }

  function applyTheme(mode) {
    var meta = document.querySelector('meta[name="color-scheme"]');
    var sysDark = mql.matches;
    if (mode === "system") {
      if (meta) meta.setAttribute("content", "light dark");
      try { localStorage.removeItem("envori-theme"); } catch (_) {}
    } else if ((mode === "dark" && sysDark) || (mode === "light" && !sysDark)) {
      if (meta) meta.setAttribute("content", mode);
      try { localStorage.removeItem("envori-theme"); } catch (_) {}
    } else {
      if (meta) meta.setAttribute("content", mode);
      try { localStorage.setItem("envori-theme", mode); } catch (_) {}
    }
    syncThemeVisuals(mode);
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
      langBtn.textContent = currentLang === "th" ? "TH / EN" : "EN / TH";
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
        if (panel) {
          panel.hidden = !isTarget;
        }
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

  function init() {
    var savedTheme = null;
    try { savedTheme = localStorage.getItem("envori-theme"); } catch (_) {}
    syncThemeVisuals(savedTheme === "light" || savedTheme === "dark" ? savedTheme : "system");

    var themeBtns = document.querySelectorAll("[data-theme-btn]");
    for (var i = 0; i < themeBtns.length; i++) {
      themeBtns[i].addEventListener("click", function () {
        applyTheme(this.getAttribute("data-theme-btn"));
      });
    }

    mql.addEventListener("change", function () {
      var saved = null;
      try { saved = localStorage.getItem("envori-theme"); } catch (_) {}
      syncThemeVisuals(saved === "light" || saved === "dark" ? saved : "system");
    });

    var langBtn = document.getElementById("lang-toggle");
    if (langBtn) {
      langBtn.addEventListener("click", function () {
        applyLanguage(currentLang === "en" ? "th" : "en");
      });
    }

    applyLanguage("en");
    initTabs();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
