import { expect, test, type Page } from "@playwright/test";
import { startDungeonFromTitle } from "./helpers/uiRuns";

const endpoint = "https://chesslayer-auth-test.supabase.co";
const authKey = "sb-chesslayer-auth-test-auth-token";
const profileKey = "chesslayer.profile.v1";
const runKey = "chesslayer.run.v2";
const debuggerKey = "chesslayer.expedition-debugger.run.v2";
const userId = "11111111-1111-4111-8111-111111111111";
const user = { id: userId, aud: "authenticated", role: "authenticated", email: "player@example.test", app_metadata: { provider: "google" }, user_metadata: {}, created_at: "2026-01-01T00:00:00Z" };

test.skip(process.env.CHESSLAYER_AUTH_MOCK !== "1", "Run with CHESSLAYER_AUTH_MOCK=1 and the dev server; never uses a real Supabase project.");

type Remote = { profile: string | null; run: { state_json: string; developer_run: boolean } | null; imports: number; writes: number; failReads?: boolean; developerAllowed?: boolean };

async function mockRemote(page: Page, remote: Remote) {
  await page.route(endpoint + "/**", async (route) => {
    const request = route.request();
    const path = new URL(request.url()).pathname;
    const method = request.method();
    const headers = { "access-control-allow-origin": "*", "access-control-allow-headers": "*", "access-control-allow-methods": "GET, POST, DELETE, OPTIONS", "content-type": "application/json" };
    const json = (value: unknown, status = 200) => route.fulfill({ status, headers, body: JSON.stringify(value) });
    if (method === "OPTIONS") return route.fulfill({ status: 204, headers });
    if (path === "/auth/v1/user") return json(user);
    if (path === "/auth/v1/logout") return route.fulfill({ status: 204, headers });
    if (path === "/rest/v1/developer_permissions") return json(remote.developerAllowed ? { user_id: userId } : null);
    if (remote.failReads && method === "GET") return json({ message: "mock read failure" }, 500);
    if (path === "/rest/v1/rpc/migrate_guest_saves" && method === "POST") {
      remote.imports++;
      if (remote.profile !== null || remote.run !== null) return json(false);
      const body = request.postDataJSON();
      expect(body.expected_user_id).toBe(userId);
      remote.profile = body.guest_profile;
      remote.run = body.guest_run === null ? null : { state_json: body.guest_run, developer_run: body.guest_developer_run };
      return json(true);
    }
    if (path === "/rest/v1/user_profiles") {
      if (method === "GET") return json(remote.profile === null ? [] : [{ state_json: remote.profile }]);
      if (method === "POST") {
        const body = request.postDataJSON();
        expect(body.user_id).toBe(userId);
        remote.profile = body.state_json; remote.writes++;
        return route.fulfill({ status: 201, headers });
      }
    }
    if (path === "/rest/v1/user_runs") {
      if (method === "GET") return json(remote.run === null ? [] : [remote.run]);
      if (method === "POST") {
        const body = request.postDataJSON();
        expect(body.user_id).toBe(userId); expect(body.slot).toBe("campaign");
        remote.run = { state_json: body.state_json, developer_run: body.developer_run };
        remote.writes++;
        return route.fulfill({ status: 201, headers });
      }
      if (method === "DELETE") { remote.run = null; return route.fulfill({ status: 204, headers }); }
    }
    throw new Error("Unexpected test request: " + method + " " + path);
  });
}

async function loginAsMockUser(page: Page) {
  const exp = Math.floor(Date.now() / 1000) + 3600;
  const encode = (value: unknown) => Buffer.from(JSON.stringify(value)).toString("base64url");
  const access_token = encode({ alg: "HS256", typ: "JWT" }) + "." + encode({ sub: userId, aud: "authenticated", exp, role: "authenticated" }) + ".fake";
  const session = { access_token, refresh_token: "test-refresh", expires_at: exp, expires_in: 3600, token_type: "bearer", user };
  await page.evaluate(({ key, session }) => localStorage.setItem(key, JSON.stringify(session)), { key: authKey, session });
  await page.reload();
}

test("게스트를 빈 원격 계정에 1회 이관하고 캠페인만 원격 저장, 로그아웃은 타이틀", async ({ page }) => {
  const remote: Remote = { profile: null, run: null, imports: 0, writes: 0 };
  await mockRemote(page, remote);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Google 로그인" })).toBeVisible();
  await startDungeonFromTitle(page);
  await expect.poll(async () => page.evaluate(key => localStorage.getItem(key), runKey)).not.toBeNull();
  const originals = await page.evaluate(async ({ profileKey, runKey, debuggerKey }) => {
    const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const p = new WebProfile();
    const profile = p.export_state(); p.free();
    localStorage.setItem(profileKey, profile);
    localStorage.setItem(debuggerKey, "debugger-local-only");
    return { profile, run: localStorage.getItem(runKey)!, debugger: localStorage.getItem(debuggerKey) };
  }, { profileKey, runKey, debuggerKey });
  await loginAsMockUser(page);
  await expect(page.getByRole("button", { name: "로그아웃" })).toBeVisible();
  await expect(page.getByRole("button", { name: /저장된 원정 이어하기/ })).toBeVisible();
  expect(remote.imports).toBe(1);
  expect(remote.profile).toBe(originals.profile);
  expect(remote.run?.state_json).toBe(JSON.parse(originals.run).run);
  const writesBeforeDebugger = remote.writes;
  const debuggerState = await page.evaluate(async (id) => {
    const { createSupabaseRunSaves } = await import("/src/game/supabaseSaveAdapters.ts");
    const adapter = createSupabaseRunSaves(id);
    await adapter.save("debugger", { state: "debugger-probe", developerRun: true });
    const loaded = await adapter.load("debugger");
    await adapter.clear("debugger");
    localStorage.setItem("chesslayer.expedition-debugger.run.v2", "debugger-local-only");
    return loaded;
  }, userId);
  expect(debuggerState).toEqual({ state: "debugger-probe", developerRun: true });
  expect(remote.writes).toBe(writesBeforeDebugger);
  await page.reload();
  await expect(page.getByRole("button", { name: /저장된 원정 이어하기/ })).toBeVisible();
  expect(remote.imports).toBe(1);
  await page.getByRole("button", { name: /저장된 원정 이어하기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
  await page.locator('.map-node:enabled[data-kind="combat"]').first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expect.poll(() => remote.writes).toBeGreaterThan(0);
  await page.getByRole("button", { name: "로그아웃" }).click();
  await expect(page.getByRole("main", { name: "타이틀 화면" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Google 로그인" })).toBeVisible();
  expect(await page.evaluate(({ profileKey, runKey, debuggerKey }) => ({
    profile: localStorage.getItem(profileKey), run: localStorage.getItem(runKey), debugger: localStorage.getItem(debuggerKey),
  }), { profileKey, runKey, debuggerKey })).toEqual(originals);
});

test("원격 프로필이 비어 있어도 기존 캠페인을 덮어쓰지 않고 원격 읽기 실패시 진행 차단", async ({ page }) => {
  const remote: Remote = { profile: null, run: { state_json: "remote-original", developer_run: false }, imports: 0, writes: 0 };
  await mockRemote(page, remote);
  await page.goto("/");
  await expect(page.getByRole("button", { name: /메인 허브 입장/ })).toBeEnabled();
  await page.evaluate(key => localStorage.setItem(key, "guest-original"), profileKey);
  await loginAsMockUser(page);
  await expect(page.getByRole("button", { name: /메인 허브 입장/ })).toBeEnabled();
  expect(remote.imports).toBe(0);
  expect(remote.run?.state_json).toBe("remote-original");
  expect(remote.writes).toBe(0);
  remote.failReads = true;
  await page.reload();
  await expect(page.getByRole("button", { name: "저장 다시 불러오기" })).toBeVisible();
  await expect(page.getByRole("button", { name: /엔진 불러오는 중/ })).toBeDisabled();
  expect(remote.writes).toBe(0);
  remote.failReads = false;
  await page.getByRole("button", { name: "저장 다시 불러오기" }).click();
  await expect(page.getByRole("button", { name: /메인 허브 입장/ })).toBeEnabled();
  expect(remote.run?.state_json).toBe("remote-original");
});

test("개발자 권한은 서버 허가 계정에만, 디버거는 공개", async ({ page }) => {
  const remote: Remote = { profile: null, run: null, imports: 0, writes: 0 };
  await mockRemote(page, remote);
  await page.goto("/");
  await page.evaluate(() => localStorage.setItem("chesslayer.developer_mode.v1", "true"));
  await page.reload();
  const checkGuestOrPlayer = async () => {
    await page.getByRole("button", { name: /메인 허브 입장/ }).click();
    await page.getByRole("button", { name: "설정" }).click();
    await expect(page.getByRole("menuitemcheckbox", { name: /개발자 모드/ })).toHaveCount(0);
    await expect(page.getByRole("region", { name: "개발자 모드 수량 조절" })).toHaveCount(0);
    await expect(page.getByRole("menuitem", { name: /원정 레코드/ })).toBeVisible();
  };
  await checkGuestOrPlayer();
  await loginAsMockUser(page);
  await checkGuestOrPlayer();
  await page.getByRole("menuitem", { name: /원정 레코드/ }).click();
  await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();
  expect(remote.writes).toBe(0);
  remote.developerAllowed = true;
  await page.goto("/");
  await page.getByRole("button", { name: /메인 허브 입장/ }).click();
  await page.getByRole("button", { name: "설정" }).click();
  await expect(page.getByRole("menuitemcheckbox", { name: /개발자 모드/ })).toBeVisible();
  await expect(page.getByRole("region", { name: "개발자 모드 수량 조절" })).toBeVisible();
  await page.getByRole("button", { name: "로그아웃" }).click();
  await checkGuestOrPlayer();
});
