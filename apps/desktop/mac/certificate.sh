#!/bin/bash
# Creates, once, the certificate that signs Bruh on this Mac. With the same signature in every version,
# macOS remembers the permissions. It is not trusted for anything else, and the key never leaves this Mac.
set -euo pipefail
name="Bruh Local"
keychain="$HOME/Library/Keychains/bruh-firma.keychain-db"
service="pe.corx.Bruh.firma"

if [[ -e "$keychain" ]]; then echo "$keychain already exists"; exit 0; fi
work=$(mktemp -d); chmod 700 "$work"
trap 'rm -rf "$work"' EXIT
secret=$(openssl rand -hex 24)
cat > "$work/cert.cnf" <<CNF
[req]
distinguished_name=dn
x509_extensions=ext
prompt=no
[dn]
CN=$name
[ext]
basicConstraints=critical,CA:false
keyUsage=critical,digitalSignature
extendedKeyUsage=critical,codeSigning
CNF
openssl req -x509 -newkey rsa:2048 -sha256 -nodes -days 7300 -config "$work/cert.cnf" -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
# macOS does not read the newer format of OpenSSL 3.
legacy=(); openssl pkcs12 -help 2>&1 | grep -q -- -legacy && legacy=(-legacy)
openssl pkcs12 -export ${legacy[@]+"${legacy[@]}"} -inkey "$work/key.pem" -in "$work/cert.pem" -name "$name" -out "$work/id.p12" -passout "pass:$secret"

# A keychain of its own, whose password stays in the login keychain.
security add-generic-password -U -s "$service" -a bruh -w "$secret"
security create-keychain -p "$secret" "$keychain"
security set-keychain-settings "$keychain"
security unlock-keychain -p "$secret" "$keychain"
security import "$work/id.p12" -k "$keychain" -P "$secret" -T /usr/bin/codesign >/dev/null
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$secret" "$keychain" >/dev/null
echo "Certificate \"$name\" is ready"
