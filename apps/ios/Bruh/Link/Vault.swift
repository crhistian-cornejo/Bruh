import Foundation
import Security

/// The keychain, only for this phone: it goes in no backup and to no other device.
nonisolated enum Vault {
    private static var place:[CFString:Any] { [kSecClass:kSecClassGenericPassword,kSecAttrService:"pe.corx.Bruh.movil",kSecAttrAccount:"pairing"] }
    static func read() -> Pairing? {
        var found:CFTypeRef?
        guard SecItemCopyMatching(place.merging([kSecReturnData:true]) { $1 } as CFDictionary,&found) == errSecSuccess, let data = found as? Data else { return nil }
        return try? JSONDecoder().decode(Pairing.self,from:data)
    }
    @discardableResult static func write(_ pairing:Pairing?) -> Bool {
        SecItemDelete(place as CFDictionary)
        guard let pairing, let data = try? JSONEncoder().encode(pairing) else { return pairing == nil }
        // After the first unlock, so a refresh in the background can read it.
        return SecItemAdd(place.merging([kSecValueData:data,kSecAttrAccessible:kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly]) { $1 } as CFDictionary,nil) == errSecSuccess
    }
}
