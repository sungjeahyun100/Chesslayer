import { defineConfig } from "@playwright/test";

const preview = process.env.CHESSLAYER_PREVIEW === "1";
const mockAuth = process.env.CHESSLAYER_AUTH_MOCK === "1";

export default defineConfig({
  testDir: "./tests",
  fullyParallel: false,
  workers: 1,
  timeout: 30_000,
  use: {
    baseURL: "http://127.0.0.1:5173",
    headless: true,
    viewport: { width: 1440, height: 1000 },
    launchOptions: process.env.CHESSLAYER_CHROME
      ? { executablePath: process.env.CHESSLAYER_CHROME }
      : {},
    screenshot: "only-on-failure",
    trace: "retain-on-failure",
  },
  webServer: {
    command: preview ? "npm run preview -- --port 5173 --strictPort" : "npm run dev",
    url: "http://127.0.0.1:5173",
    reuseExistingServer: !mockAuth && !preview && !process.env.CI,
    env: mockAuth ? { VITE_SUPABASE_URL: "https://chesslayer-auth-test.supabase.co", VITE_SUPABASE_ANON_KEY: "test-only-key" } : undefined,
    timeout: 30_000,
  },
});
