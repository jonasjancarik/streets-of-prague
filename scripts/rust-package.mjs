// Compatibility entry point. The Stage 2 ad-hoc copier is retired: all preview
// and full input packages use the same finite manifest/binary/identity verifier.
import {packageCli} from './rust-package-windows.mjs';

if (!process.argv[2]) {
  console.error('rust-package: use build --binary <exact executable> --public <dir> --data <map> --out <fresh dir> [--target exact-host-target] [--profile preview|full-city|country] [--dry-run]. See docs/rust-windows-portable.md and docs/rust-native-unix-readiness.md. No package was created.');
  process.exitCode = 1;
} else {
  await packageCli(process.argv.slice(2));
}
