// How to get Bruh on each device: what it needs, what is typed and what the computer says back. From the README of the repository and of each app.
const clone = [['git clone git@github.com:crhistian-cornejo/Bruh.git', ["Cloning into 'Bruh'..."]], ['cd Bruh', []]];
const built = ['   Compiling bruh_core v0.0.1', '   Compiling bruh-native v0.0.1', '    Finished `release` profile [optimized] target(s)'];
export const WAYS = {
  mac: { name: 'Mac', logo: 'apple', shell: 'Terminal', needs: ['macOS 14 or later', 'Xcode 27', 'Rust 1.95 or later', 'Python 3'], note: 'The first build takes several minutes.', lines: [...clone, ['scripts/build.sh', built], ['open ~/Library/Caches/bruh-build/native/"Bruh Native.app"', []]] },
  win: { name: 'Windows', logo: 'windows', shell: 'PowerShell', needs: ['Rust 1.95 or later', 'Visual Studio C++ build tools', 'Python 3'], note: 'The first build takes several minutes. Windows has had little use on real PCs so far.', lines: [...clone, ['.\\scripts\\build.ps1', built], ['& "$env:LOCALAPPDATA\\bruh-build\\Bruh Native\\bruh-native.exe"', []]] },
  iphone: { name: 'iPhone', logo: 'apple', shell: 'Terminal', needs: ['iOS 26 or later', 'A Mac with Xcode', 'Rust with the iOS targets'], note: 'In Xcode, choose your team and press Run. Then pair it with a one-time code.', lines: [...clone, ['open apps/ios/Bruh.xcodeproj', []]] },
  android: { name: 'Android', logo: 'android', shell: 'Terminal', needs: ['Android SDK 37.2 and NDK 30', 'Java 21', 'cargo-ndk'], note: 'Install the APK it leaves on your phone, then pair it with a one-time code.', lines: [...clone, ['apps/android/build.sh', ['BUILD SUCCESSFUL']], ['open ~/Library/Caches/bruh-build/android', []]] },
};
const safe = (t) => t.replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]);
export const needs = (way) => way.needs.map((n) => `<li><svg class="gi" aria-hidden="true"><use href="#i-check"/></svg>${n}</li>`).join('');
export const typed = (way) => way.lines.map(([line, says]) => `<span class="cmd">${safe(line)}</span>${says.map((s) => `<span class="out" aria-hidden="true">${safe(s)}</span>`).join('')}`).join('');

// Keep the call to action and the build commands on the same device.
export function device() {
  if (/Android/i.test(navigator.userAgent)) return 'android';
  if (/iPhone|iPod/i.test(navigator.userAgent)) return 'iphone';
  if (navigator.platform.startsWith('Win')) return 'win';
  if (navigator.platform.startsWith('Mac')) return 'mac';
}
