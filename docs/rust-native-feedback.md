# Native feedback export and hosted review

F1 → W → F saves a local Native feedback report through the ordinary Save As
dialog. F1 → W → B then opens the fixed existing hosted start page with the
native-feedback flag. Import the saved JSON, inspect its Native picture and
information, write a message (and optionally an email address), then press the
existing Send button. Native itself makes no feedback HTTP request.

The hosted import entry is enabled only on that explicit URL and when the
existing VITE_FEEDBACK_URL configuration is present. It runs in the start menu
before World loading. This Source change still needs the normal future hosted
deployment before a live player can complete import/send there. If the deployed
page has no import entry, keep the exported file. No deployment, live message,
newsletter signup, challenge, telemetry request or email was performed here.

The sop-native-feedback/1 capsule has only format, context, scenario and a PNG
data URL. Context/scenario are explicit compact Native diagnostics, not a browser
replay or full saved game. They include actual map/build, Native version/GPU,
clock/weather, camera and labelled current Native car/walker/air state. They
contain no automatic profile, local file path, environment or full QA dump.
The real current clean Source capture pass omits HUD/minimap. The same captured
RGBA pixels are reduced to a maximum1280 on either edge before PNG/capsule
encoding, including ordinary HD/fullscreen frames. Native does not capture the
browser scene or attach a screenshot of its hosted page.

Native captures only a genuine ready Source target/current camera. Before the
readback it reserves the actual same-extent target color/depth/post/mirror plus
output/readback GPU bytes and the concurrent RGBA/reduction/PNG/base64/JSON CPU
envelope from the same Cache. The original target remains charged. Its16MP raw
capture bound,8MiB PNG and12MiB capsule are explicit. Real credit refusal keeps
the paused scene/report and shows failure; no cache or graphics cap is raised.
GPU wait failure stops the actual device before refunding the duplicate region.
Save As cancellation, existing files and unsafe scripted destinations preserve
the existing gameplay/save owners. Scripted exports reuse the same existing
canonical docs/evidence path policy and require the open ordinary service panel.

The hosted importer checks file bytes, exact schema, text limits, PNG signature,
IHDR format/dimensions and pixel bound before image decoding. It converts locally
to at most1280-pixel JPEG and enforces the Worker's2,500,000-character limit.
The player reviews the actual Native image/context before opening the existing
message form. No file read or import sends anything. Closing during decoding
invalidates that completion; retry keeps the accepted attachment. The explicit
Send preserves the same Native context/scenario/JPEG instead of the browser's
screenshot or test snapshot. Existing Worker Origin, rate, honeypot, message and
email limits are unchanged; newsletter verification remains browser-owned.
No Worker endpoint, binding or abuse-control change is included.

Checks use existing fixtures:

- node scripts/check-form-deadlines.mjs: fourteen existing mocked deadline/error
  cases plus Native bounds, canceled decode, review, explicit-send and retained
  Native payload/retry. All requests are intercepted stand-ins.
- Native --test native_photo filter
  native_feedback::tests::actual_hd_pixels_reduce_to_importable_rgba_png_and_native_only_capsule
  checks actual PNG encoding/decoding from1920×1080 to1280×720 and strict capsule
  fields, Unicode text/overflow refusal and fixed route identity.
- Existing native_controls_help service-page test covers both feedback footer
  actions and cancellation while preserving prior pause and prepaid rows.
- Existing rust-route-smoke.mjs --ui-only --fast --pointer-ui with a genuine
  noon on-foot --seed-profile exports the real clean
  Native frame/report in its own evidence folder, verifies bounded PNG and frozen
  gameplay, and records no Native submission. It never opens/sends the hosted form.

Native/device capture, actual hosted deployment/import/user-send acceptance and
all broader Stage9/update services remain separately required qualification.

R107 frozen1065d177/source45585c50 passes the focused ordinary pointer/UI run
1796517973112-15284 using the existing genuine noon water-route foot seed.
It exports1,159,268B of actual clean Native960×640 PNG/context capsule, preserves
held gameplay, and passes pause/CS/EN/audio/graphics/camera/help/credits/saved-list
controls. The Web services screenshot is readable at the ordinary viewport.
OS pointer delivery, actual hosted import/send and platform gates remain open;
no HTTP submission or form sending was exercised.
