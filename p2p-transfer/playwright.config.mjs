import { defineConfig, devices } from "playwright/test";

const profiles = {
    chromium: "Desktop Chrome",
    webkit: "Desktop Safari",
    firefox: "Desktop Firefox",
    "iphone-13": "iPhone 13",
    "pixel-7": "Pixel 7",
    "ipad-mini": "iPad Mini",
};

const baseURL = "http://127.0.0.1:4173";

export default defineConfig({
    testDir: "./tests/browser",
    forbidOnly: Boolean(process.env.CI),
    use: { baseURL, trace: "retain-on-failure" },
    projects: Object.entries(profiles).map(([name, profile]) => ({
        name,
        use: { ...devices[profile] },
    })),
    webServer: {
        command: "node tests/browser/serve.mjs",
        url: baseURL,
    },
});
