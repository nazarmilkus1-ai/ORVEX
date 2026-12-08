import assert from "node:assert/strict";
import test from "node:test";

import { API_ERROR_CODES, localizeApiError, setActiveLocale } from "../src/i18n.ts";

const locales = ["uk", "en", "ru"];

test("every registered API error code has a translation in all supported locales", () => {
  assert.equal(new Set(API_ERROR_CODES).size, API_ERROR_CODES.length);

  for (const locale of locales) {
    setActiveLocale(locale);
    for (const code of API_ERROR_CODES) {
      const message = localizeApiError(code, "fallback");
      assert.notEqual(message, "fallback", `${code} is missing ${locale} translation`);
      assert.ok(message.trim().length > 0, `${code} has an empty ${locale} translation`);
    }
  }
});

test("unknown API error codes preserve the server fallback", () => {
  for (const locale of locales) {
    setActiveLocale(locale);
    assert.equal(
      localizeApiError("future_error_code", "Server fallback"),
      "Server fallback"
    );
  }
});

test("missing API error codes preserve the server fallback", () => {
  for (const locale of locales) {
    setActiveLocale(locale);
    assert.equal(localizeApiError(undefined, "Server fallback"), "Server fallback");
  }
});

test("API error messages follow the selected locale", () => {
  setActiveLocale("uk");
  const ukrainian = localizeApiError("unauthorized", "fallback");
  setActiveLocale("en");
  const english = localizeApiError("unauthorized", "fallback");
  setActiveLocale("ru");
  const russian = localizeApiError("unauthorized", "fallback");

  assert.notEqual(ukrainian, english);
  assert.notEqual(english, russian);
  assert.notEqual(ukrainian, russian);
});
