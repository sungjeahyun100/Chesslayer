import { expect, test, type Page } from "@playwright/test";
import { enterMainHub, startExpeditionFromHub } from "./helpers/uiRuns";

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
    if (path === "/auth/v1/authorize") {
      const params = new URL(request.url()).searchParams;
      expect(params.get("provider")).toBe("google");
      const callback = new URL(params.get("redirect_to")!);
      expect(callback.hostname).toBe("127.0.0.1");
      callback.searchParams.set("code", "test-code");
      return route.fulfill({ status: 302, headers: { location: callback.href } });
    }
    if (path === "/auth/v1/token" && method === "POST") {
      expect(request.postDataJSON().auth_code).toBe("test-code");
      return json(mockSession());
    }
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

function mockSession() {
  const exp = Math.floor(Date.now() / 1000) + 3600;
  const encode = (value: unknown) => Buffer.from(JSON.stringify(value)).toString("base64url");
  const access_token = encode({ alg: "HS256", typ: "JWT" }) + "." + encode({ sub: userId, aud: "authenticated", exp, role: "authenticated" }) + ".fake";
  return { access_token, refresh_token: "test-refresh", expires_at: exp, expires_in: 3600, token_type: "bearer", user };
}

async function loginAsMockUser(page: Page) {
  await page.evaluate(({ key, session }) => localStorage.setItem(key, JSON.stringify(session)), { key: authKey, session: mockSession() });
  await page.reload();
  await expectDirectHubEntry(page);
}

async function expectDirectHubEntry(page: Page) {
  const firstScreen = page.getByRole("main", { name: /^(로그인|베타 안내|메인 허브|타이틀 화면)$/ });
  expect(await firstScreen.getAttribute("aria-label")).toBe("메인 허브");
}

async function returnToSignedInTitle(page: Page) {
  await page.getByRole("button", { name: "설정" }).click();
  await page.getByRole("button", { name: "타이틀 화면으로 돌아가기" }).click();
  const title = page.getByRole("main", { name: "타이틀 화면" });
  await expect(title).toHaveClass(/\blogin-gate\b/);
  return title;
}

test("Google 로그인 한 번으로 진입하고 로그인 직후에만 베타 안내를 표시한다", async ({ page }) => {
  await mockRemote(page, { profile: null, run: null, imports: 0, writes: 0 });
  await page.goto("/");
  await page.getByRole("button", { name: "Google 로그인" }).click();
  const notice = page.getByRole("main", { name: "베타 안내" });
  await expect(notice).toBeVisible();
  await notice.getByRole("button", { name: "안내 건너뛰기" }).click();
  await expect(page.getByRole("button", { name: "로그아웃" })).toBeVisible();
  await expect(page.getByRole("button", { name: "1층 출정 시작" })).toBeEnabled();
  await page.setViewportSize({ width: 390, height: 844 });
  const title = await returnToSignedInTitle(page);
  await expect(page.locator(".home, .topbar")).toHaveCount(0);
  await expect(title.getByRole("heading", { name: "CHESSLAYER", exact: true })).toBeVisible();
  await expect(title.getByRole("link", { name: "이용약관" })).toHaveAttribute("href", "/terms.html");
  await expect(title.getByRole("link", { name: "개인정보처리방침" })).toHaveAttribute("href", "/privacy.html");
  await expect(title.getByText(user.email)).toBeVisible();
  await expect(title.getByRole("button", { name: "로그아웃" })).toBeEnabled();
  await expect(title.getByRole("button", { name: /게스트 로그인|Google 로그인|저장된 원정 이어하기/ })).toHaveCount(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
  await title.getByRole("button", { name: "메인 허브 입장" }).click();
  await expectDirectHubEntry(page);
  await page.reload();
  await expectDirectHubEntry(page);
  await expect(notice).toHaveCount(0);
  const restoredTitle = await returnToSignedInTitle(page);
  await restoredTitle.getByRole("button", { name: "로그아웃" }).click();
  await expect(page.getByRole("main", { name: "로그인" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Google 로그인" })).toBeEnabled();
});

test("Google 로그인 오류를 표시하고 게스트로 진입하면 오류가 사라진다", async ({ page }) => {
  await mockRemote(page, { profile: null, run: null, imports: 0, writes: 0 });
  await page.goto("/");
  await page.evaluate(async () => {
    const { supabase } = await import("/src/auth/supabaseClient.ts");
    supabase.auth.signInWithOAuth = async () => { throw new Error("테스트 인증 오류"); };
  });
  await page.getByRole("button", { name: "Google 로그인" }).click();
  const alert = page.getByRole("alert");
  await expect(alert).toContainText("테스트 인증 오류");
  await expect(page.getByRole("button", { name: "Google 로그인" })).toBeEnabled();
  await enterMainHub(page);
  await expect(alert).toHaveCount(0);
});

test("게스트 편성과 원정을 빈 원격 계정에 1회 이관하고 로그아웃하면 로그인 게이트로 돌아간다", async ({ page }) => {
  const remote: Remote = { profile: null, run: null, imports: 0, writes: 0 };
  await mockRemote(page, remote);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Google 로그인" })).toBeVisible();
  await page.evaluate(async (key) => {
    const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    profile.developer_set_meta_currency(200);
    profile.developer_add_discoveries("pawn", 3);
    localStorage.setItem(key, profile.export_state());
    profile.free();
  }, profileKey);
  await page.reload();
  await enterMainHub(page);
  await page.getByRole("button", { name: "제작대", exact: true }).click();
  await page.getByRole("searchbox", { name: "기물 검색" }).fill("pawn");
  await page.getByRole("button", { name: "제작하기 (70 C)", exact: true }).click();
  await page.getByRole("button", { name: "인벤토리 보기" }).click();
  await page.getByRole("button", { name: "배치 위치 선택" }).click();
  await page.getByRole("button", { name: "d2 빈칸" }).click();
  await page.getByRole("button", { name: "합류 확인" }).click();
  await page.getByRole("button", { name: "← 메인 화면으로 돌아가기" }).click();
  await expect(page.getByRole("button", { name: "d2 폰" })).toBeVisible();
  await startExpeditionFromHub(page);
  await expect.poll(async () => page.evaluate(key => localStorage.getItem(key), runKey)).not.toBeNull();
  const originals = await page.evaluate(({ profileKey, runKey, debuggerKey }) => {
    const profile = localStorage.getItem(profileKey);
    localStorage.setItem(debuggerKey, "debugger-local-only");
    return { profile, run: localStorage.getItem(runKey)!, debugger: localStorage.getItem(debuggerKey) };
  }, { profileKey, runKey, debuggerKey });
  expect(originals.profile).not.toBeNull();
  await page.getByRole("button", { name: "Google 로그인" }).click();
  await expect(page.getByRole("button", { name: "로그아웃" })).toBeVisible();
  await expect(page.getByRole("button", { name: /저장된 원정 이어하기/ })).toBeVisible();
  await expect(page.getByRole("button", { name: "d2 빈칸" })).toBeVisible();
  await expect(page.getByLabel("메타 재화")).toHaveText("130 C");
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
  const title = await returnToSignedInTitle(page);
  await title.getByRole("button", { name: /저장된 원정 이어하기/ }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
  await page.locator('.map-node:enabled[data-kind="combat"]').first().click();
  await expect(page.locator('main[data-phase="combat"]')).toBeVisible();
  await expect.poll(() => remote.writes).toBeGreaterThan(0);
  await page.getByRole("button", { name: "로그아웃" }).click();
  await expect(page.getByRole("main", { name: "로그인" })).toBeVisible();
  await expect(page.getByRole("button", { name: "게스트 로그인" })).toBeEnabled();
  await expect(page.getByRole("button", { name: "Google 로그인" })).toBeEnabled();
  expect(await page.evaluate(({ profileKey, runKey, debuggerKey }) => ({
    profile: localStorage.getItem(profileKey), run: localStorage.getItem(runKey), debugger: localStorage.getItem(debuggerKey),
  }), { profileKey, runKey, debuggerKey })).toEqual(originals);
});

test("원격 프로필이 비어 있어도 기존 캠페인을 덮어쓰지 않고 원격 읽기 실패시 진행 차단", async ({ page }) => {
  const remote: Remote = { profile: null, run: { state_json: "remote-original", developer_run: false }, imports: 0, writes: 0 };
  await mockRemote(page, remote);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "게스트 로그인" })).toBeEnabled();
  await page.evaluate(key => localStorage.setItem(key, "guest-original"), profileKey);
  await loginAsMockUser(page);
  const dungeon = page.getByRole("button", { name: "1층 출정 시작" });
  await expect(dungeon).toBeEnabled();
  expect(remote.imports).toBe(0);
  expect(remote.run?.state_json).toBe("remote-original");
  expect(remote.writes).toBe(0);
  remote.failReads = true;
  await page.reload();
  await expect(page.getByRole("button", { name: "저장 다시 불러오기" })).toBeVisible();
  await expect(dungeon).toBeDisabled();
  expect(remote.writes).toBe(0);
  remote.failReads = false;
  await page.getByRole("button", { name: "저장 다시 불러오기" }).click();
  await expect(dungeon).toBeEnabled();
  expect(remote.run?.state_json).toBe("remote-original");
});

test("개발자 권한은 서버 허가 계정에만, 디버거는 공개", async ({ page }) => {
  const remote: Remote = { profile: null, run: null, imports: 0, writes: 0 };
  await mockRemote(page, remote);
  await page.goto("/");
  await page.evaluate(() => localStorage.setItem("chesslayer.developer_mode.v1", "true"));
  await page.reload();
  const checkGuestOrPlayer = async () => {
    await enterMainHub(page);
    await page.getByRole("button", { name: "설정" }).click();
    await expect(page.getByRole("button", { name: /개발자 모드/ })).toHaveCount(0);
    await expect(page.getByText("개발자 프로필 도구", { exact: true })).toHaveCount(0);
    await expect(page.getByRole("link", { name: "원정 레코드" })).toBeVisible();
  };
  await checkGuestOrPlayer();
  await loginAsMockUser(page);
  await checkGuestOrPlayer();
  await page.getByRole("link", { name: "원정 레코드" }).click();
  await expect(page.getByRole("button", { name: "원정 시작" })).toBeVisible();
  expect(remote.writes).toBe(0);
  remote.developerAllowed = true;
  await page.goto("/");
  await expect(page.getByRole("button", { name: "1층 출정 시작" })).toBeEnabled();
  await page.getByRole("button", { name: "설정" }).click();
  await expect(page.getByRole("button", { name: /개발자 모드/ })).toBeVisible();
  await expect(page.getByText("개발자 프로필 도구", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "로그아웃" }).click();
  await checkGuestOrPlayer();
});

test("허가된 개발자 원정에서 강화한 기물을 복원하고 정산한다", async ({ page }) => {
  await mockRemote(page, { profile: null, run: null, imports: 0, writes: 0, developerAllowed: true });
  await page.goto("/");
  await loginAsMockUser(page);
  await page.getByRole("button", { name: "설정" }).click();
  await page.getByRole("button", { name: /개발자 모드/ }).click();
  await startExpeditionFromHub(page);
  await page.getByRole("button", { name: "원정 현황", exact: true }).click();
  await page.getByRole("button", { name: /아군 퀸$/ }).click();
  const tree = page.getByRole("region", { name: /강화 경로 지도/ });
  await tree.getByRole("button", { name: /가면의 귀부인 · 즉시 변경/ }).click();
  await expect(page.getByRole("button", { name: /아군 가면의 귀부인$/ })).toBeVisible();
  await tree.getByRole("button", { name: /붉은 귀부인 · 즉시 변경/ }).click();
  await expect(page.getByRole("button", { name: /아군 붉은 귀부인$/ })).toBeVisible();
  await page.reload();
  await enterMainHub(page);
  await page.getByRole("button", { name: /저장된 원정 이어하기/ }).click();
  await page.getByRole("button", { name: "원정 현황", exact: true }).click();
  await page.getByRole("button", { name: /아군 붉은 귀부인$/ }).click();
  await tree.locator('.skill-node[data-kind="5"]').click();
  await expect(page.getByRole("button", { name: /아군 퀸$/ })).toBeVisible();
  await page.getByRole("button", { name: "원정 현황 닫기" }).click();
  await page.getByRole("button", { name: "원정 포기", exact: true }).click();
  await page.getByRole("button", { name: "원정 포기 확정" }).click();
  await expect(page.getByRole("region", { name: "원정 정산" })).toBeVisible();
});
