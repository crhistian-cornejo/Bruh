//! Places of the real world and pictures of a map, from MapKit: no key, and it never asks where the user is (`here` does).
//! Both wait for Apple's servers, so they are called away from the thread that draws.
use std::{ptr::NonNull, sync::mpsc, time::Duration};

use block2::RcBlock;
use dispatch2::{DispatchQoS, DispatchQueue, GlobalQueueIdentifier};
use objc2::{AnyThread, MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSBitmapImageFileType, NSBitmapImageRep};
use objc2_core_location::CLLocationCoordinate2D;
use objc2_foundation::{NSDictionary, NSError, NSRange, NSSize, NSString};
// `MKPlacemark` is what every version of macOS that Bruh runs on has.
#[allow(deprecated)]
use objc2_map_kit::{MKAnnotation, MKCoordinateRegion, MKCoordinateSpan, MKDirections, MKDirectionsRequest, MKDirectionsResponse, MKDirectionsTransportType, MKLocalSearch, MKLocalSearchRequest, MKLocalSearchResponse, MKLocalSearchResultType, MKMapItem, MKMapSnapshot, MKMapSnapshotOptions, MKMapSnapshotter, MKPlacemark, MKPointOfInterestFilter, MKStandardMapConfiguration, MKStandardMapEmphasisStyle};

use crate::Done;

/// A place as MapKit knows it. There are no ratings or prices: they are not made up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found { pub name: String, pub address: Option<String>, pub lat: f64, pub lon: f64, pub category: &'static str, pub phone: Option<String>, pub url: Option<String>, pub utc: Option<f64> }

fn category(kind: &str) -> &'static str {
    match kind.trim_start_matches("MKPOICategory") {
        "Restaurant" => "restaurant", "Cafe" | "Bakery" => "cafe", "Nightlife" | "Brewery" | "Winery" | "Distillery" => "bar", "Hotel" | "Campground" => "hotel",
        "Store" | "FoodMarket" => "shop", "Museum" => "museum", "Park" | "NationalPark" => "park", "Beach" => "beach", "Hospital" | "Pharmacy" => "health",
        "PublicTransport" | "Airport" | "Parking" => "transport", _ => "other",
    }
}
fn found(item: &MKMapItem) -> Option<Found> {
    // `placemark` is what every version of macOS that Bruh runs on has.
    #[allow(deprecated)]
    let (name, mark) = unsafe { (item.name()?.to_string(), item.placemark()) };
    let at = unsafe { mark.coordinate() };
    let web = unsafe { item.url() }.and_then(|u| u.absoluteString()).map(|s| s.to_string());
    Some(Found {
        name, lat: (at.latitude * 1e6).round() / 1e6, lon: (at.longitude * 1e6).round() / 1e6,
        address: unsafe { mark.title() }.map(|t| t.to_string()).filter(|t| !t.is_empty()),
        category: unsafe { item.pointOfInterestCategory() }.map_or("other", |k| category(&k.to_string())),
        phone: unsafe { item.phoneNumber() }.map(|p| p.to_string()),
        // To know whether it is open now, there and not here.
        utc: unsafe { item.timeZone() }.map(|z| z.secondsFromGMT() as f64 / 3600.0),
        // Only https is shown; a site that still says http answers the same there.
        url: web.map(|u| u.strip_prefix("http://").map_or(u.clone(), |rest| format!("https://{rest}"))),
    })
}

/// One search. MapKit answers on the main thread, so it is asked there and waited for here.
/// `venues` leaves streets and towns out: what is looked for is somewhere to go.
fn ask(words: String, around: Option<(f64, f64)>, venues: bool) -> Done<Vec<Found>> {
    if MainThreadMarker::new().is_some() { return Err(t!("La búsqueda no puede hacerse en el hilo de la ventana.").into()); }
    let (tell, told) = mpsc::channel::<Done<Vec<Found>>>();
    DispatchQueue::main().exec_async(move || unsafe {
        let request = MKLocalSearchRequest::new();
        request.setNaturalLanguageQuery(Some(&NSString::from_str(&words)));
        if venues { request.setResultTypes(MKLocalSearchResultType::PointOfInterest); }
        if let Some((latitude, longitude)) = around {
            request.setRegion(MKCoordinateRegion { center: CLLocationCoordinate2D { latitude, longitude }, span: MKCoordinateSpan { latitudeDelta: 0.05, longitudeDelta: 0.05 } });
        }
        let search = MKLocalSearch::initWithRequest(MKLocalSearch::alloc(), &request);
        // Held by the block until it answers.
        let held: Retained<MKLocalSearch> = search.clone();
        let done = RcBlock::new(move |answer: *mut MKLocalSearchResponse, _: *mut NSError| {
            let _ = &held;
            let all = match answer.as_ref() {
                Some(a) => Ok(a.mapItems().iter().filter_map(|i| found(&i)).collect()),
                None => Err(t!("No se encontró nada con esa búsqueda, o no hay conexión.").to_owned()),
            };
            let _ = tell.send(all);
        });
        search.startWithCompletionHandler(RcBlock::as_ptr(&done));
    });
    told.recv_timeout(Duration::from_secs(15)).map_err(|_| t!("El mapa tardó demasiado en contestar.").to_owned())?
}

/// Places for `query` around a point, the closest first.
pub fn around(query: &str, at: (f64, f64)) -> Done<Vec<Found>> {
    if query.trim().is_empty() { return Err(t!("Falta qué buscar.").into()); }
    let mut all = ask(query.trim().into(), Some(at), true)?;
    all.sort_by(|a, b| km(a, at).total_cmp(&km(b, at)));
    all.truncate(12);
    Ok(all)
}
/// Places for `query` near a town or a district said in words. Without `near`, what the words say.
pub fn search(query: &str, near: &str) -> Done<Vec<Found>> {
    let (query, near) = (query.trim(), near.trim());
    if query.is_empty() { return Err(t!("Falta qué buscar.").into()); }
    let twelve = |mut all: Vec<Found>| { all.truncate(12); all };
    if near.is_empty() { return ask(query.into(), None, true).map(twelve); }
    // The words with the place in them find what is there, but sometimes only one or two; what is around those fills the rest.
    let mut all = ask(format!("{query} {near}"), None, true).unwrap_or_default();
    // Where "there" is: among what was found by name, and only without that, where the maps say the place is (which for a
    // district can be a street of another one with its name).
    let around = if all.len() >= 2 { middle(&all) } else { ask(near.into(), None, false).ok().and_then(|f| f.first().map(|f| (f.lat, f.lon))) };
    if let Some(around) = around { merge(&mut all, ask(query.into(), Some(around), true).unwrap_or_default(), around); }
    if all.is_empty() { return Err(t!("No se encontró nada con esa búsqueda, o no hay conexión.").into()); }
    Ok(twelve(all))
}
fn km(f: &Found, to: (f64, f64)) -> f64 { ((f.lat - to.0).powi(2) + ((f.lon - to.1) * to.0.to_radians().cos()).powi(2)).sqrt() * 111.32 }
/// The point in the middle of what was found, which one far away does not move.
fn middle(all: &[Found]) -> Option<(f64, f64)> {
    let median = |mut v: Vec<f64>| { v.sort_by(f64::total_cmp); v.get((v.len().checked_sub(1)?) / 2).copied() };
    Some((median(all.iter().map(|f| f.lat).collect())?, median(all.iter().map(|f| f.lon).collect())?))
}
/// Drops what is of another town and adds what is close and was not there.
fn merge(all: &mut Vec<Found>, more: Vec<Found>, around: (f64, f64)) {
    all.retain(|f| km(f, around) <= 25.0);
    for f in more { if km(&f, around) <= 5.0 && !all.iter().any(|a| a.name == f.name && a.address == f.address) { all.push(f); } }
}

/// A way from one point to another: the line it draws, its meters and its seconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Way { pub points: Vec<(f64, f64)>, pub meters: f64, pub seconds: f64 }
pub fn way(from: (f64, f64), to: (f64, f64), walk: bool) -> Done<Way> {
    if MainThreadMarker::new().is_some() { return Err(t!("La ruta no puede pedirse en el hilo de la ventana.").into()); }
    let (tell, told) = mpsc::channel::<Done<Way>>();
    DispatchQueue::main().exec_async(move || unsafe {
        #[allow(deprecated)]
        let item = |p: (f64, f64)| MKMapItem::initWithPlacemark(MKMapItem::alloc(), &MKPlacemark::initWithCoordinate(MKPlacemark::alloc(), CLLocationCoordinate2D { latitude: p.0, longitude: p.1 }));
        let request = MKDirectionsRequest::new();
        request.setSource(Some(&item(from)));
        request.setDestination(Some(&item(to)));
        request.setTransportType(if walk { MKDirectionsTransportType::Walking } else { MKDirectionsTransportType::Automobile });
        let asked = MKDirections::initWithRequest(MKDirections::alloc(), &request);
        // Held by the block until it answers.
        let held = asked.clone();
        let done = RcBlock::new(move |answer: *mut MKDirectionsResponse, _: *mut NSError| {
            let _ = &held;
            let found = answer.as_ref().and_then(|a| a.routes().firstObject()).map(|r| {
                let line = r.polyline();
                let mut all = vec![CLLocationCoordinate2D { latitude: 0.0, longitude: 0.0 }; line.pointCount()];
                if let Some(first) = NonNull::new(all.as_mut_ptr()) && !all.is_empty() { line.getCoordinates_range(first, NSRange::new(0, all.len())); }
                Way { points: thin(all.into_iter().map(|c| (c.latitude, c.longitude)).collect(), 160), meters: r.distance(), seconds: r.expectedTravelTime() }
            });
            let _ = tell.send(found.ok_or_else(|| t!("No hay una ruta entre esos puntos, o no hay conexión.").to_owned()));
        });
        asked.calculateDirectionsWithCompletionHandler(RcBlock::as_ptr(&done));
    });
    told.recv_timeout(Duration::from_secs(20)).map_err(|_| t!("La ruta tardó demasiado.").to_owned())?
}
/// At most about `most` points, dropping first the ones that bend the line least.
fn thin(all: Vec<(f64, f64)>, most: usize) -> Vec<(f64, f64)> {
    if all.len() <= most { return all; }
    let squeeze = all[0].0.to_radians().cos();
    let mut allowed = 1e-5;
    loop {
        let mut keep = vec![false; all.len()];
        (keep[0], keep[all.len() - 1]) = (true, true);
        let mut left = vec![(0, all.len() - 1)];
        while let Some((a, b)) = left.pop() {
            let (dx, dy) = ((all[b].1 - all[a].1) * squeeze, all[b].0 - all[a].0);
            let long = dx.hypot(dy);
            let off = |i: usize| { let (x, y) = ((all[i].1 - all[a].1) * squeeze, all[i].0 - all[a].0); if long < 1e-12 { x.hypot(y) } else { (x * dy - y * dx).abs() / long } };
            let Some(far) = (a + 1..b).max_by(|&i, &j| off(i).total_cmp(&off(j))) else { continue };
            if off(far) > allowed { keep[far] = true; left.extend([(a, far), (far, b)]); }
        }
        let kept: Vec<_> = all.iter().zip(&keep).filter(|k| *k.1).map(|k| *k.0).collect();
        if kept.len() <= most { return kept; }
        allowed *= 1.6;
    }
}

/// A picture of a map and where each of the asked points fell in it, from 0 to 1 and from its top left.
pub struct Shot { pub png: Vec<u8>, pub points: Vec<(f32, f32)> }

/// `width` and `height` are in points.
pub fn snapshot(center: (f64, f64), span: (f64, f64), width: f64, height: f64, dark: bool, at: &[(f64, f64)]) -> Done<Shot> {
    let at = at.to_vec();
    let (tell, told) = mpsc::channel::<Done<Shot>>();
    let coordinate = |p: (f64, f64)| CLLocationCoordinate2D { latitude: p.0, longitude: p.1 };
    let queue = DispatchQueue::global_queue(GlobalQueueIdentifier::QualityOfService(DispatchQoS::UserInitiated));
    let shooter = unsafe {
        let options = MKMapSnapshotOptions::new();
        options.setRegion(MKCoordinateRegion { center: coordinate(center), span: MKCoordinateSpan { latitudeDelta: span.0, longitudeDelta: span.1 } });
        options.setSize(NSSize { width, height });
        options.setAppearance(NSAppearance::appearanceNamed(if dark { NSAppearanceNameDarkAqua } else { NSAppearanceNameAqua }).as_deref());
        // A quiet map: the pins are what matters, not every shop around them.
        let quiet = MKStandardMapConfiguration::initWithEmphasisStyle(MKStandardMapConfiguration::alloc(), MKStandardMapEmphasisStyle::Muted);
        quiet.setPointOfInterestFilter(Some(&MKPointOfInterestFilter::filterExcludingAllCategories()));
        options.setPreferredConfiguration(&quiet);
        MKMapSnapshotter::initWithOptions(MKMapSnapshotter::alloc(), &options)
    };
    let done = RcBlock::new(move |shot: *mut MKMapSnapshot, _: *mut NSError| {
        let made = NonNull::new(shot).ok_or_else(|| t!("No pude dibujar el mapa.").to_owned()).and_then(|shot| unsafe {
            let shot = shot.as_ref();
            let image = shot.image();
            let size = image.size();
            let tiff = image.TIFFRepresentation().ok_or(t!("No pude leer el mapa."))?;
            // Of its sizes, the smallest that is sharp on a retina screen.
            let reps = NSBitmapImageRep::imageRepsWithData(&tiff);
            let wanted = (size.width * 2.0) as isize;
            let rep = reps.iter().filter(|r| r.pixelsWide() >= wanted).min_by_key(|r| r.pixelsWide()).or_else(|| reps.iter().max_by_key(|r| r.pixelsWide()))
                .and_then(|r| r.downcast::<NSBitmapImageRep>().ok()).ok_or(t!("No pude leer el mapa."))?;
            let png = rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()).ok_or(t!("No pude guardar el mapa."))?.to_vec();
            // A picture of a Mac counts from its bottom left.
            let points = at.iter().map(|&p| { let q = shot.pointForCoordinate(coordinate(p)); ((q.x / size.width) as f32, 1.0 - (q.y / size.height) as f32) }).collect();
            Ok(Shot { png, points })
        });
        let _ = tell.send(made);
    });
    unsafe { shooter.startWithQueue_completionHandler(&queue, RcBlock::as_ptr(&done)) };
    told.recv_timeout(Duration::from_secs(20)).map_err(|_| t!("El mapa tardó demasiado.").to_owned())?
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_is_of_another_town_goes_and_what_is_close_comes_in() {
        let at = |name: &str, lat: f64| super::Found { name: name.into(), address: None, lat, lon: 0.0, category: "other", phone: None, url: None, utc: None };
        let mut all = vec![at("a", 0.0), at("b", 0.01), at("another town", 1.0)];
        assert_eq!(super::middle(&all), Some((0.01, 0.0)));
        super::merge(&mut all, vec![at("b", 0.01), at("c", 0.02), at("too far", 0.1)], (0.01, 0.0));
        assert_eq!(all.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
    }
    #[test]
    fn a_long_way_keeps_its_shape_with_few_points() {
        let line: Vec<(f64, f64)> = (0..2000).map(|i| { let t = i as f64 / 2000.0; (t * 0.1, (t * 9.0).sin() * 0.02) }).collect();
        let few = super::thin(line.clone(), 160);
        assert!(few.len() <= 160 && few.len() > 20 && few[0] == line[0] && few.last() == line.last());
        assert_eq!(super::thin(line[..5].to_vec(), 160), line[..5]);
    }
    #[test]
    fn a_kind_of_place_is_one_of_ours() {
        assert_eq!((super::category("MKPOICategoryRestaurant"), super::category("MKPOICategoryNightlife"), super::category("MKPOICategoryZoo")), ("restaurant", "bar", "other"));
    }
}
