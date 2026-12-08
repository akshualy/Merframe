const PREFERENCES_KEY = "merframe.preferences";
const overlayWindow = location.hash.startsWith("#/overlay/");
const darkSystem = matchMedia("(prefers-color-scheme: dark)");
const themeStyle = document.head.appendChild(document.createElement("style"));
const pixel = document
  .createElement("canvas")
  .getContext("2d", { willReadFrequently: true });
const noTransitions = document.createElement("style");
noTransitions.textContent =
  "*, *::before, *::after { transition: none !important; }";
let applied = [];

function perceivedBrightness(hex) {
  const [red, green, blue] = [1, 3, 5].map((start) =>
    Number.parseInt(hex.slice(start, start + 2), 16),
  );

  return (red * 299 + green * 587 + blue * 114) / 1000;
}

function isDark(hex) {
  return perceivedBrightness(hex) < 128;
}

function readableOn(hex) {
  return isDark(hex) ? "#ffffff" : "#000000";
}

function colourTokens(colours, dark) {
  return {
    ...colours,
    "primary-foreground": readableOn(colours.primary),
    "secondary-foreground": readableOn(colours.secondary),
    "accent-foreground": readableOn(colours.accent),
    input: dark
      ? "color-mix(in oklch, var(--foreground) 15%, transparent)"
      : "color-mix(in oklch, var(--foreground) 45%, var(--background))",
    ring: "color-mix(in oklch, var(--foreground) 40%, var(--background))",
  };
}

function applyTheme(theme, colours) {
  applied = [theme, colours];
  document.head.appendChild(noTransitions);
  const coloured = Boolean(colours);
  const dark = coloured
    ? isDark(colours.background)
    : overlayWindow ||
      theme === "dark" ||
      (theme !== "light" && darkSystem.matches);
  const root = document.documentElement;

  root.classList.toggle("dark", dark);
  if (!overlayWindow) {
    root.style.colorScheme = dark ? "dark" : "light";
  }

  const declarations = coloured
    ? Object.entries(colourTokens(colours, dark)).map(
        ([token, colour]) => `--${token}: ${colour};`,
      )
    : [];
  themeStyle.textContent = `html:root { ${declarations.join(" ")} }`;
  getComputedStyle(root).color;
  requestAnimationFrame(() => noTransitions.remove());

  return dark ? "dark" : "light";
}

function hexOf(colour) {
  pixel.clearRect(0, 0, 1, 1);
  pixel.fillStyle = colour;
  pixel.fillRect(0, 0, 1, 1);
  const channels = [...pixel.getImageData(0, 0, 1, 1).data.slice(0, 3)];

  return `#${channels.map((channel) => channel.toString(16).padStart(2, "0")).join("")}`;
}

function themeColoursOf(theme, tokens) {
  const previous = applied;
  applyTheme(theme, null);
  const style = getComputedStyle(document.documentElement);
  const colours = Object.fromEntries(
    tokens.map((token) => [token, hexOf(style.getPropertyValue(`--${token}`))]),
  );

  applyTheme(...previous);
  return colours;
}

function completedThemeColours(partial, tokens) {
  const given = Object.fromEntries(
    Object.entries(partial)
      .filter(([, colour]) => colour !== null)
      .map(([token, colour]) => [token, hexOf(colour)]),
  );
  const scheme = isDark(given.background) ? "dark" : "light";

  return { ...themeColoursOf(scheme, tokens), ...given };
}

function themeColoursFor(theme, preferences) {
  if (theme === "custom") {
    return preferences.themeColours ?? null;
  }

  if (theme === "gtk" && preferences.gtkThemeColours) {
    return { ...preferences.gtkThemeColours, ...preferences.gtkThemeOverrides };
  }

  return null;
}

function applyStoredTheme() {
  const stored =
    JSON.parse(localStorage.getItem(PREFERENCES_KEY) ?? "{}").state ?? {};
  const theme = stored.theme ?? localStorage.getItem("theme") ?? "system";
  const themed = !overlayWindow || stored.overlaysUseTheme;

  applyTheme(theme, themed ? themeColoursFor(theme, stored) : null);
}

applyStoredTheme();
if (overlayWindow) {
  addEventListener("storage", (event) => {
    if (event.key === PREFERENCES_KEY) {
      applyStoredTheme();
    }
  });
}
