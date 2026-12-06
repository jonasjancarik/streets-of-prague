// Compatibility entry point. The Stage 2 ad-hoc copier is retired: all preview
// and full input packages use the same finite manifest/PE/identity verifier.
import {packageCli} from './rust-package-windows.mjs';

if (!process.argv[2]) {
  console.error('rust-package: use build --binary <exact exe> --public <dir> --data <map> --out <fresh dir> [--profile preview|full-city|country] [--dry-run]. See docs/rust-windows-portable.md. No package was created.');
  process.exitCode = 1;
} else {
  packageCli(process.argv.slice(2));
}
