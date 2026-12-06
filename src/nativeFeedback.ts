// Explicit local-file import. No request, telemetry, browser screenshot or game
// snapshot is made here; the existing feedback form owns the user's Send.
export const MAX_CAPSULE = 12 * 1024 * 1024;
export const MAX_PNG = 8 * 1024 * 1024;
export const MAX_EDGE = 1280;
export type NativeReport = { context: string; scenario: string; png: Uint8Array; width: number; height: number };
const PREFIX = 'data:image/png;base64,';
export function nativeReport(text: string): NativeReport {
  if (text.length > MAX_CAPSULE) throw Error('The Native report is too large.');
  const value: unknown = JSON.parse(text);
  if (!value || typeof value !== 'object' || Array.isArray(value)) throw Error('Not a Native feedback report.');
  const v = value as Record<string, unknown>;
  if (Object.keys(v).sort().join(',') !== 'context,format,scenario,screenshot' || v.format !== 'sop-native-feedback/1'
    || typeof v.context !== 'string' || typeof v.scenario !== 'string' || typeof v.screenshot !== 'string'
    || !v.context.startsWith('Streets of Prague Native') || v.context.length > 4000 || v.scenario.length > 4000
    || /[\u0000-\u0008\u000b\u000c\u000e-\u001f]/.test(v.context + v.scenario)) throw Error('Invalid Native report fields.');
  if (!v.screenshot.startsWith(PREFIX)) throw Error('The Native report needs its PNG picture.');
  const base64 = v.screenshot.slice(PREFIX.length);
  if (!base64.length || base64.length % 4 || base64.length > Math.ceil(MAX_PNG / 3) * 4
    || !/^[A-Za-z0-9+/]+={0,2}$/.test(base64)) throw Error('Invalid Native picture size or encoding.');
  const raw = atob(base64);
  if (raw.length < 33 || raw.length > MAX_PNG) throw Error('Invalid Native PNG size.');
  const png = Uint8Array.from(raw, c => c.charCodeAt(0));
  const signature = [137,80,78,71,13,10,26,10,0,0,0,13,73,72,68,82];
  if (!signature.every((b,i) => png[i] === b)) throw Error('Invalid Native PNG header.');
  const header = new DataView(png.buffer), width = header.getUint32(16), height = header.getUint32(20);
  if (!width || !height || width > MAX_EDGE || height > MAX_EDGE || width * height > MAX_EDGE * MAX_EDGE
    || png[24] !== 8 || png[25] !== 6 || png[26] || png[27] || png[28]) throw Error('Native picture dimensions or format are unsupported.');
  return { context: v.context, scenario: v.scenario, png, width, height };
}
export async function nativeJpeg(report: NativeReport): Promise<string> {
  // Header/pixel bounds were checked before the browser decoder is entered.
  const bitmap = await createImageBitmap(new Blob([new Uint8Array(report.png)], { type: 'image/png' }));
  try {
    if (bitmap.width !== report.width || bitmap.height !== report.height) throw Error('Native picture dimensions changed.');
    const canvas = document.createElement('canvas'); canvas.width = report.width; canvas.height = report.height;
    const context = canvas.getContext('2d'); if (!context) throw Error('Picture conversion is unavailable.');
    context.drawImage(bitmap, 0, 0);
    let jpeg = canvas.toDataURL('image/jpeg', .85);
    if (jpeg.length > 2_500_000) jpeg = canvas.toDataURL('image/jpeg', .65);
    if (!jpeg.startsWith('data:image/jpeg;base64,') || jpeg.length > 2_500_000) throw Error('The Native picture is too large to send.');
    return jpeg;
  } finally { bitmap.close(); }
}
