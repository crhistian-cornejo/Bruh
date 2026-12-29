import CoreLocation

/// Asks the system once where the phone is, with its permission. Nothing of it is written down or stays here.
final class Locator:NSObject, @preconcurrency CLLocationManagerDelegate {
    enum Found { case here(lat:Double,lon:Double,accuracy:Double), refused, unknown }
    private let manager = CLLocationManager()
    private var told:CheckedContinuation<Found,Never>?

    override init() {
        super.init()
        manager.delegate = self
        manager.desiredAccuracy = kCLLocationAccuracyNearestTenMeters
    }
    /// With the app in front: the first time, the system asks the user.
    func ask() async -> Found {
        guard told == nil else { return .unknown }
        return await withCheckedContinuation { done in
            told = done
            go()
        }
    }
    private func go() {
        guard told != nil else { return }
        switch manager.authorizationStatus {
        case .notDetermined: manager.requestWhenInUseAuthorization()
        case .authorizedWhenInUse, .authorizedAlways: manager.requestLocation()
        default: end(.refused)
        }
    }
    private func end(_ found:Found) { told?.resume(returning:found); told = nil }

    func locationManagerDidChangeAuthorization(_ manager:CLLocationManager) { if manager.authorizationStatus != .notDetermined { go() } }
    func locationManager(_ manager:CLLocationManager,didUpdateLocations locations:[CLLocation]) {
        guard let last = locations.last, last.horizontalAccuracy >= 0 else { return end(.unknown) }
        end(.here(lat:last.coordinate.latitude,lon:last.coordinate.longitude,accuracy:last.horizontalAccuracy))
    }
    func locationManager(_ manager:CLLocationManager,didFailWithError error:Error) { end((error as? CLError)?.code == .denied ? .refused : .unknown) }
}
