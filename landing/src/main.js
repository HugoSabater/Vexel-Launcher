import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/inter/700.css";
import "@fontsource/jetbrains-mono/400.css";
import "@fontsource/jetbrains-mono/500.css";
import "@fontsource/jetbrains-mono/600.css";
import "./styles.css";

const FALLBACK_VERSION = "v1.1.1";
const FALLBACK_DOWNLOAD_URL =
  "https://github.com/HugoSabater/Vexel-Launcher/releases/download/v1.1.1/Vexel.Launcher_1.1.1_x64-setup.exe";
const LATEST_RELEASE_API =
  "https://api.github.com/repos/HugoSabater/Vexel-Launcher/releases/latest";

function fallbackCopyText(text) {
  const textarea = document.createElement("textarea");
  textarea.value = text;
  textarea.setAttribute("readonly", "");
  textarea.style.position = "fixed";
  textarea.style.opacity = "0";
  document.body.appendChild(textarea);
  textarea.select();
  let ok = false;
  try {
    ok = document.execCommand("copy");
  } catch {
    ok = false;
  } finally {
    document.body.removeChild(textarea);
  }
  return ok;
}

function wireCopySha256() {
  const btn = document.getElementById("copy-sha256-btn");
  const hashEl = document.getElementById("sha256-value");
  const statusEl = document.getElementById("copy-sha256-label");
  if (!btn || !hashEl || !statusEl) return;

  let resetTimer = 0;

  const setCopiedVisualState = (copied) => {
    btn.classList.toggle("border-emerald-500/50", copied);
    btn.classList.toggle("bg-emerald-500/15", copied);
    btn.classList.toggle("text-emerald-300", copied);
    btn.classList.toggle("border-white/[0.1]", !copied);
    btn.classList.toggle("bg-[#0D1118]", !copied);
    btn.classList.toggle("text-slate-200", !copied);
  };

  btn.addEventListener("click", async () => {
    const hash = hashEl.textContent?.trim() ?? "";
    if (!hash) return;

    let copied = false;
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(hash);
        copied = true;
      } else {
        copied = fallbackCopyText(hash);
      }
    } catch {
      copied = fallbackCopyText(hash);
    }

    window.clearTimeout(resetTimer);
    if (copied) {
      statusEl.textContent = "Copiado ✓";
      setCopiedVisualState(true);
      resetTimer = window.setTimeout(() => {
        statusEl.textContent = "Copiar SHA-256";
        setCopiedVisualState(false);
      }, 2200);
    } else {
      statusEl.textContent = "Selecciona y copia";
      setCopiedVisualState(false);
    }
  });
}

async function resolveLatestRelease() {
  const downloadLinks = document.querySelectorAll("[data-download-cta]");
  const versionBadges = document.querySelectorAll("[data-release-version]");

  const applyUrl = (url, versionLabel) => {
    downloadLinks.forEach((el) => {
      if (el instanceof HTMLAnchorElement) {
        el.href = url;
      }
    });
    if (versionLabel) {
      versionBadges.forEach((el) => {
        el.textContent = versionLabel;
      });
    }
  };

  applyUrl(FALLBACK_DOWNLOAD_URL, FALLBACK_VERSION);

  const controller = new AbortController();
  const timer = window.setTimeout(() => controller.abort(), 4000);
  try {
    const resp = await fetch(LATEST_RELEASE_API, {
      headers: { Accept: "application/vnd.github+json" },
      signal: controller.signal,
    });
    if (!resp.ok) return;
    const data = await resp.json();
    const assets = Array.isArray(data?.assets) ? data.assets : [];
    const isValidReleaseAsset = (a, suffix) =>
      typeof a?.name === "string" &&
      a.name.toLowerCase().endsWith(suffix) &&
      typeof a?.browser_download_url === "string" &&
      a.browser_download_url.startsWith(
        "https://github.com/HugoSabater/Vexel-Launcher/releases/download/",
      );

    const exeAsset =
      assets.find((a) => isValidReleaseAsset(a, "-setup.exe")) ??
      assets.find((a) => isValidReleaseAsset(a, ".exe"));

    const tag =
      typeof data?.tag_name === "string" && data.tag_name.trim()
        ? data.tag_name.trim()
        : FALLBACK_VERSION;
    if (exeAsset) {
      applyUrl(exeAsset.browser_download_url, tag);
    }
  } catch {
    // Silent fallback to v1.1.1 direct release URL
  } finally {
    window.clearTimeout(timer);
  }
}

wireCopySha256();
void resolveLatestRelease();
