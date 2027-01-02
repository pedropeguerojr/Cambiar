// Signs updates, so Cambiar can tell a real one from a fake. Used by release.sh.
//   swift tools/sign.swift keygen KEYFILE     makes a private key and prints its public half
//   swift tools/sign.swift public KEYFILE     prints the public half
//   swift tools/sign.swift sign KEYFILE       signs what comes in on standard input
import CryptoKit
import Foundation

let args = CommandLine.arguments
func stop(_ why: String) -> Never { FileHandle.standardError.write((why + "\n").data(using: .utf8)!); exit(1) }
func hex(_ data: Data) -> String { data.map { String(format: "%02x", $0) }.joined() }
guard args.count == 3 else { stop("usage: sign.swift keygen|public|sign KEYFILE") }
let file = args[2]

if args[1] == "keygen" {
    // Losing the key means people who have Cambiar can't be updated: never write over one.
    guard !FileManager.default.fileExists(atPath: file) else { stop("There is already a key at \(file)") }
    let key = Curve25519.Signing.PrivateKey()
    guard FileManager.default.createFile(atPath: file, contents: key.rawRepresentation.base64EncodedData(), attributes: [.posixPermissions: 0o600]) else { stop("Couldn't write \(file)") }
    print(hex(key.publicKey.rawRepresentation))
} else {
    guard let text = try? String(contentsOfFile: file, encoding: .utf8), let raw = Data(base64Encoded: text.trimmingCharacters(in: .whitespacesAndNewlines)),
          let key = try? Curve25519.Signing.PrivateKey(rawRepresentation: raw) else { stop("Couldn't read the key at \(file)") }
    switch args[1] {
    case "public": print(hex(key.publicKey.rawRepresentation))
    case "sign": print(hex(try! key.signature(for: FileHandle.standardInput.readDataToEndOfFile())))
    default: stop("usage: sign.swift keygen|public|sign KEYFILE")
    }
}
