# Observability Fix Candidates

### AC-1 · Silent Error Swallowing in handleCategoriesRoute
Strength: Strong
Files: src/routes/pages.js
Snippet:
```
  if (!m || req.method !== 'GET') return false;
  try {
    respondJson(res, 200, await pages.listPagesGroupedByCategory(m[1]));
  } catch (err) {
    respondJson(res, 500, { error: err.message });
  }
  return true;
```

Problem:
The `catch` block in `handleCategoriesRoute` silently swallows the error by wrapping it in a 500 response without logging the error to `console.error` or rethrowing it — making it invisible to operators and logs. Since the project has no metrics or logging framework beyond `console.error`, this failure is unobservable and unactionable. If `pages.listPagesGroupedByCategory` throws an unhandled error (e.g., due to a bug or data corruption), it will not surface in logs or telemetry, and the user will only see a generic 500 response — leaving the root cause undetected.

Solution:
Replace the `catch` block with:

```js
catch (err) {
  console.error('Error in handleCategoriesRoute:', err);
  respondJson(res, 500, { error: err.message });
}
```

This logs the error to `console.error` (the only available logging primitive) while still returning the 500 response — ensuring both user experience and operator observability are preserved.

Benefits:
Once fixed, operators can detect and debug failures in `handleCategoriesRoute` via console logs — enabling faster incident response and preventing silent degradation of the service. The fix uses only available primitives and does not require adding metrics or external logging systems.

### AC-2 · Silent 500 Errors Without Logging
Strength: Strong
Files: src/routes/pages.js
Snippet:
```
    const page = await pages.getHomePage(m[1]);
    if (!page) return respondJson(res, 404, { error: 'no home page yet' }), true;
    respondJson(res, 200, page);
  } catch (err) {
    respondJson(res, 500, { error: err.message });
  }
  return true;
```

Problem:
The `catch` block in `handleHomeRoute` emits a 500 response but does not log the error — and since the project has no third-party logging system, the only available primitive is `console.error`. The error is silently swallowed without context, making it impossible to diagnose why a 500 was returned (e.g., database failure, invalid page data). The function contract requires returning `true` on completion, so rethrowing is not an option — but logging is critical for observability.

Solution:
Log the error with message and stack trace using `console.error`, then return `true` to satisfy the function contract. The response is already emitted, so no further action is needed — but logging ensures the error is captured for debugging.

Benefits:
Errors that previously went unlogged (like database failures or invalid page data) will now appear in console logs with full context, enabling faster diagnosis and resolution of 500 responses in production.

### AC-3 · Silent Error Handling in Page Template Creation
Strength: Strong
Files: src/routes/pages.js
Snippet:
```
        try {
          const created = await pages.createPageFromTemplate(spaceId, slug, body.templateId, { title: body.title });
          respondJson(res, 201, created);
        } catch (err) {
          const status = /already exists/.test(err.message) ? 409 : 400;
          respondJson(res, status, { error: err.message });
        }
```

Problem:  
The `try...catch` block around `pages.createPageFromTemplate(...)` silently catches and rethrows an error with a status code and message, but does not log the error for observability. In a production environment, this means that failures (e.g., database errors, template resolution failures, or validation errors) are not recorded in logs, making debugging and monitoring impossible. The error is also not rethrown — it’s consumed and returned as a status response — which may mask real system failures.

Solution:  
Log the error with sufficient context (spaceId, slug, templateId) before responding, and rethrow if needed (though in this case, since the response is already constructed, logging is sufficient for observability hygiene). Since the project has no metrics system, we log to stderr using `console.error` (as this is Node.js code).

Benefits:  
Once fixed, failures during template-based page creation will be logged with context, enabling observability and debugging without altering behavior. The system will no longer silently swallow errors — even if they are handled gracefully — making it easier to detect and respond to real-world failures.

### AC-4 · Silent error swallow in wikiforge template fetch
Strength: Strong
Files: ui/agent-manager-wiki-tab.js
Snippet:
```
    if (!wikiforgeTemplatesCache) {
      try {
        wikiforgeTemplatesCache = await fetchJson(`${base}/api/templates`);
      } catch (e) {
        wikiforgeTemplatesCache = [];
      }
    }
```

Problem:
In `renderAgentManagerWikiTab`, the `catch (e)` block that guards the `fetchJson` call to `${base}/api/templates` assigns an empty array to `wikiforgeTemplatesCache` without ever referencing the caught error `e`. The variable is bound but discarded, so a network failure, a 500 from the server, or a malformed response all produce the exact same observable state as a legitimate empty list: an empty cache with zero log output. Because `wikiforgeTemplatesCache` is a module-level variable that, once set (even to `[]`), short-circuits the `if (!wikiforgeTemplatesCache)` guard on every subsequent render, a single transient failure permanently masks the real templates list for the lifetime of the page session, and no developer or user has any console trace to distinguish "server returned no templates" from "the request never succeeded."

Solution:
Inside the existing `catch (e)` block, emit `console.error('Failed to fetch wikiforge templates:', e);` immediately before the `wikiforgeTemplatesCache = [];` assignment. This uses only the `console.error` primitive already sanctioned by the project's logging convention, adds no dependency, preserves the graceful-degradation behavior (the app still renders with an empty list rather than crashing), and gives the developer a single, searchable log line that names the endpoint and carries the original error object (status, message, stack) for diagnosis. No rethrow is warranted here because the caller's contract is "best-effort cache population" and the UI is designed to tolerate an empty list.

Benefits:
A transient or permanent API outage now produces a visible, greppable console entry that identifies the failing endpoint and the underlying error, eliminating the ambiguity between "empty list" and "fetch failed." Debugging time for template-related UI bugs drops from "reproduce and guess" to "read the log line." The module-level cache still degrades gracefully, so no user-facing behavior changes; the fix is purely additive observability.

### AC-5 · Silent Error Swallowing in Page Detail Rendering
Strength: Strong
Files: ui/agent-manager-wiki-tab.js
Snippet:
```
      try {
        const page = await fetchJson(`${base}/api/spaces/${WIKIFORGE_SPACE_ID}/pages/${encodeURIComponent(wikiforgeSelectedSlug)}`);
        detailHtml = renderPageDetail(page);
      } catch (e) {
        detailHtml = `<div class="wikiforge-page-detail"><em>Could not load page: ${escapeHtml(e.message)}</em></div>`;
      }
    }
```

Problem:
The `try...catch` block around line 206–226 catches an error from `fetchJson` but does not log the error or rethrow it. Instead, it renders a generic user-facing message “Could not load page: ...”, which hides the root cause (network failure, backend error, malformed response) from developers and ops teams. Since the project has no metrics system, no telemetry can be emitted, but `console.error` is already used elsewhere in the codebase for error reporting — making logging the only viable observability path. The error is silently swallowed without trace, making debugging impossible.

Solution:
Log the caught error with sufficient context using `console.error` so that it appears in console output or logs (if the app runs in a logged environment). The fix preserves the user-facing message while surfacing the error to developers. No rethrow is needed since no caller is designed to handle it — the fix only ensures observability.

Benefits:
Once fixed, any failure to load a page (due to network, backend, or response issues) will be visible in console logs or server logs, enabling faster debugging and root-cause analysis. The user experience remains unchanged — the error message is still shown — but the system now has observability for the underlying failure.

### AC-6 · Silent error swallow in wikiforge template cache fetch
Strength: Strong
Files: ui/secondbrain-tab.js
Snippet:
```
    if (!wikiforgeTemplatesCache) {
      try {
        wikiforgeTemplatesCache = await fetchJson(`${base}/api/templates`);
      } catch (e) {
        wikiforgeTemplatesCache = [];
      }
    }
```

Problem:
Inside `renderSecondBrainTab`, the `catch (e)` block that guards the `fetchJson(`${base}/api/templates`)` call assigns `wikiforgeTemplatesCache = []` and then discards the caught error entirely. There is no `console.error`, no `console.warn`, no rethrow, and no other surfacing. If the `/api/templates` endpoint is down, misconfigured, or returns a non-JSON body, the tab silently renders an empty template set and the operator has zero signal that the fetch failed. Because this project has no metrics/telemetry system and no third-party logging framework, the only available primitive is the `console` API, and the error is currently invisible.

Solution:
Add a single `console.error` call inside the existing `catch (e)` block, before the `wikiforgeTemplatesCache = []` assignment, that logs the caught error object together with the URL that was fetched so the operator can identify which request failed. The `wikiforgeTemplatesCache = []` fallback assignment is preserved exactly as-is (no rethrow, no change to control flow), so the function still degrades gracefully to an empty template list. No new dependency is introduced and no metric or counter is fabricated.

Benefits:
Once the endpoint fails, the operator sees a clear, context-rich error in the Node console (including the URL and the original error stack) instead of a silent empty template list. This makes the failure diagnosable without adding any new infrastructure, while the graceful-degradation contract (render with an empty cache rather than crash) remains intact.

```js
      try {
        wikiforgeTemplatesCache = await fetchJson(`${base}/api/templates`);
      } catch (e) {
        console.error(`[wikiforge] failed to load templates from ${base}/api/templates; rendering with empty cache`, e);
        wikiforgeTemplatesCache = [];
      }
```

### AC-7 · Log the swallowed template-fetch error in renderPropertyForagerWikiTab
Strength: Strong
Files: ui/propertyforager-wiki-tab.js
Snippet:
```
    if (!wikiforgeTemplatesCache) {
      try {
        wikiforgeTemplatesCache = await fetchJson(`${base}/api/templates`);
      } catch (e) {
        wikiforgeTemplatesCache = [];
      }
    }
```

Problem:
In `renderPropertyForagerWikiTab`, the `if (!wikiforgeTemplatesCache)` block wraps `await fetchJson(\`${base}/api/templates\`)` in a `try`, and its `catch (e)` binds the error but never uses it. The catch assigns `wikiforgeTemplatesCache = []`, which is a deliberate fallback, so the variable is always a usable array. The problem is that the error is discarded: a network failure, a 500 response, or malformed JSON from `/api/templates` produces no console output and no trace of why templates are missing. The tab renders as if the space simply has no templates, so a real backend fault goes unseen.

Solution:
Keep the existing `wikiforgeTemplatesCache = [];` fallback unchanged and log the caught error before it, using the `console.warn` call the project already uses for this kind of issue. For example: `console.warn('wikiforge: failed to load templates, using empty list', e);` Passing the error object preserves the status or message needed to identify the failing request. Do not rethrow: the templates are optional for this tab, and rethrowing would abort `renderPropertyForagerWikiTab` and change its control flow. The change is limited to this one catch block.

Benefits:
A failing `/api/templates` request becomes visible in the browser console with the error attached, so a backend or network problem can be diagnosed instead of appearing as an empty template list. The tab's behavior for users is otherwise unchanged, because the fallback to an empty array still runs.
