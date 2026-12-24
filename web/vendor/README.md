`net.js` is [Trystero](https://github.com/dmotz/trystero) 0.27.0 and
[qrcode-generator](https://github.com/kazuhikoarase/qrcode-generator) 2.0.4, both under the MIT licence, in one file:

```sh
npm i trystero@0.27.0 qrcode-generator@2.0.4 esbuild
cat > entry.js <<'EOF'
export { joinRoom, getRelaySockets, defaultRelayUrls } from "trystero";
export { default as qrcode } from "qrcode-generator";
EOF
npx esbuild entry.js --bundle --minify --format=esm --target=es2022 --legal-comments=inline --outfile=net.js
```
