import assert from "node:assert/strict";
import test from "node:test";

import { ApiRequestError, loadOptionalResource } from "../src/dashboard-access.ts";

test("an optional resource resolves to null when the role lacks permission", async () => {
  const result = await loadOptionalResource(
    Promise.reject(new ApiRequestError("Forbidden", 403))
  );

  assert.equal(result, null);
});

test("an optional resource preserves successful values", async () => {
  const value = { display_name: "Staff", locale: "uk" };

  assert.deepEqual(await loadOptionalResource(Promise.resolve(value)), value);
});

test("an optional resource does not hide authentication or server failures", async () => {
  await assert.rejects(
    loadOptionalResource(Promise.reject(new ApiRequestError("Unauthorized", 401))),
    (error) => error instanceof ApiRequestError && error.status === 401
  );
  await assert.rejects(
    loadOptionalResource(Promise.reject(new ApiRequestError("Unavailable", 503))),
    (error) => error instanceof ApiRequestError && error.status === 503
  );
});

test("role assignment is available to users.manage or roles.manage", async () => {
  const { canAssignMemberRoles } = await import("../src/dashboard-access.ts");

  assert.equal(canAssignMemberRoles(["users.manage"]), true);
  assert.equal(canAssignMemberRoles(["roles.manage"]), true);
  assert.equal(canAssignMemberRoles(["servers.read"]), false);
  assert.equal(canAssignMemberRoles([]), false);
});
