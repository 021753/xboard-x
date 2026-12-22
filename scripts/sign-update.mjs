import { createHash, createPrivateKey, createPublicKey, sign } from 'node:crypto'
import { createReadStream, readFileSync } from 'node:fs'
import { basename } from 'node:path'

const [, , pem, version, file, name = file && basename(file)] = process.argv
if (!pem || !version || (version !== '--public-key' && !file) || /[\r\n]/.test(version + name)) {
  throw new Error('node scripts/sign-update.mjs private.pem (--public-key | VERSION FILE [published-filename])')
}
const key = createPrivateKey(readFileSync(pem))
if (key.asymmetricKeyType !== 'ed25519') throw new Error('Expected Ed25519 private key')
const pub = createPublicKey(key).export({ format: 'jwk' }).x
console.log('XB_UPDATE_PUBLIC_KEY=' + Buffer.from(pub, 'base64url').toString('base64'))
if (version === '--public-key') process.exit(0)
const digest = createHash('sha256')
for await (const chunk of createReadStream(file)) digest.update(chunk)
const hash = digest.digest('hex')
const payload = ['xboard-update-v1', version, name, hash].join('\n')
const signature = sign(null, Buffer.from(payload), key).toString('base64')
console.log('XB_UPDATE_SIGNATURES=' + JSON.stringify({ [hash]: signature }))
