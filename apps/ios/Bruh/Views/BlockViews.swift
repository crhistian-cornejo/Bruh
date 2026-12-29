import MapKit
import SwiftUI

/// Items one after another that drop to the next line when they do not fit.
struct FlowLayout:Layout {
    var spacing:CGFloat = 8
    private func place(_ subviews:Subviews,width:CGFloat) -> (points:[CGPoint],size:CGSize) {
        var points = [CGPoint](), x = 0.0, y = 0.0, row = 0.0, widest = 0.0
        for view in subviews {
            var size = view.sizeThatFits(.unspecified)
            size.width = min(size.width,width)
            if x > 0 && x+size.width > width { x = 0; y += row+spacing; row = 0 }
            points.append(CGPoint(x:x,y:y))
            x += size.width+spacing; row = max(row,size.height); widest = max(widest,x-spacing)
        }
        return (points,CGSize(width:widest,height:y+row))
    }
    func sizeThatFits(proposal:ProposedViewSize,subviews:Subviews,cache:inout ()) -> CGSize { place(subviews,width:proposal.width ?? .infinity).size }
    func placeSubviews(in bounds:CGRect,proposal:ProposedViewSize,subviews:Subviews,cache:inout ()) {
        for (view,point) in zip(subviews,place(subviews,width:bounds.width).points) {
            view.place(at:CGPoint(x:bounds.minX+point.x,y:bounds.minY+point.y),proposal:ProposedViewSize(width:bounds.width,height:nil))
        }
    }
}

private struct BlockTitle:View {
    let title:String?
    var body:some View { if let title { Text(title).font(.headline).accessibilityAddTraits(.isHeader) } }
}
/// What was left out: never silently.
private struct Left:View {
    let count:Int
    var body:some View { if count > 0 { Text("Hay \(count) más que no se muestran.").font(.caption).foregroundStyle(.secondary) } }
}
private struct Stars:View {
    let rating:Double
    var reviews:Int?
    var body:some View {
        HStack(spacing:3) {
            Image(systemName:"star.fill").imageScale(.small)
            Text(rating,format:.number.precision(.fractionLength(1))).fontWeight(.semibold)
            if let reviews { Text("(\(reviews.formatted()))").foregroundStyle(.secondary) }
        }
        .monospacedDigit().accessibilityElement(children:.ignore)
        .accessibilityLabel([String(localized:"\(rating.formatted(.number.precision(.fractionLength(1)))) estrellas"),reviews.map { String(localized:"\($0) reseñas") }].compactMap { $0 }.joined(separator:", "))
    }
}
/// The sites whose photos the user asked to see, until the app closes.
@MainActor @Observable private final class PhotoSites {
    static let shared = PhotoSites()
    var allowed = Set<String>()
}
/// A picture from the web. Without it, or while it comes, a quiet ground: the layout never jumps. One from a site that is not
/// known is not asked for until the user touches it.
private struct Picture:View {
    let url:URL
    /// Room for the words; a small one only shows its symbol.
    var wide = true
    var body:some View {
        Color.primary.opacity(0.06).overlay {
            if photoFree(url,allowed:PhotoSites.shared.allowed) {
                AsyncImage(url:url,transaction:Transaction(animation:.smooth)) { phase in
                    if let image = phase.image { image.resizable().scaledToFill() }
                    else if phase.error != nil { Image(systemName:"photo").foregroundStyle(.tertiary) }
                }
                .accessibilityHidden(true)
            } else if let site = photoSite(url) { ask(site) }
        }
        .clipped()
    }
    private func ask(_ site:String) -> some View {
        VStack(spacing:8) {
            Image(systemName:"photo").font(wide ? .title3 : .body)
            if wide { Text("Cargar las fotos de \(site)").font(.caption.weight(.medium)).multilineTextAlignment(.center).lineLimit(3) }
        }
        .foregroundStyle(Color.ink2).padding(wide ? 12 : 0).frame(maxWidth:.infinity,maxHeight:.infinity).contentShape(.rect)
        // Over the gesture of the row or card it sits in.
        .highPriorityGesture(TapGesture().onEnded { PhotoSites.shared.allowed.insert(site); Haptics.play(.tap) })
        .accessibilityElement(children:.ignore).accessibilityLabel("Cargar las fotos de \(site)").accessibilityAddTraits(.isButton)
        .accessibilityAction { PhotoSites.shared.allowed.insert(site) }
    }
}
/// A picture an answer links to, under the same rule: one from a site that is not known waits for a touch. A GIF moves.
struct WebPicture:View {
    let url:URL, alt:String
    @State private var shown:(data:Data,size:CGSize)?
    @State private var failed = false
    private var free:Bool { photoFree(url,allowed:PhotoSites.shared.allowed) }
    var body:some View {
        Group {
            if let shown {
                Moving(data:shown.data).aspectRatio(shown.size,contentMode:.fit).clipShape(.rect(cornerRadius:Radius.inner,style:.continuous))
                    .frame(maxWidth:300,maxHeight:300,alignment:.leading).accessibilityLabel(alt.isEmpty ? String(localized:"Imagen") : alt)
            } else if !free, let site = photoSite(url) {
                Button("Cargar la imagen de \(site)",systemImage:"photo") { PhotoSites.shared.allowed.insert(site); Haptics.play(.tap) }
                    .buttonStyle(Press()).font(.footnote.weight(.medium)).foregroundStyle(Color.ink2).frame(minHeight:44)
            } else if failed {
                Label(alt.isEmpty ? String(localized:"No llegó la imagen") : alt,systemImage:"photo").font(.footnote).foregroundStyle(Color.ink2)
            } else {
                RoundedRectangle(cornerRadius:Radius.inner,style:.continuous).fill(Color.soft).frame(width:200,height:150)
            }
        }
        .task(id:free) {
            guard free, shown == nil else { return }
            var asked = URLRequest(url:url)
            asked.timeoutInterval = 20
            // Nothing bigger than a phone should hold at once.
            guard let (data,reply) = try? await URLSession.shared.data(for:asked), reply.url?.scheme == "https", data.count <= 8 << 20,
                  let size = UIImage(data:data)?.size, size.width > 0, size.height > 0 else { failed = !Task.isCancelled; return }
            withAnimation(.calm) { shown = (data,size) }
        }
    }
}
/// The words for the photos that wait, where their places are too small to hold them.
private struct PhotoAsks:View {
    let urls:[URL]
    private var sites:[String] {
        Array(Set(urls.filter { !photoFree($0,allowed:PhotoSites.shared.allowed) }.compactMap(photoSite))).sorted()
    }
    var body:some View {
        ForEach(sites,id:\.self) { site in
            Button("Cargar las fotos de \(site)",systemImage:"photo") { PhotoSites.shared.allowed.insert(site) }
                .buttonStyle(.plain).font(.caption.weight(.medium)).foregroundStyle(Color.ink2)
        }
    }
}

// MARK: Places

extension Places.Place {
    var symbol:String {
        switch category {
        case "restaurant": "fork.knife"
        case "cafe": "cup.and.saucer"
        case "bar": "wineglass"
        case "hotel": "bed.double"
        case "shop": "bag"
        case "museum": "building.columns"
        case "park": "tree"
        case "beach": "beach.umbrella"
        case "health": "cross.case"
        case "transport": "tram"
        default: "mappin"
        }
    }
    var kind:String? {
        ["restaurant":String(localized:"Restaurante"),"cafe":String(localized:"Café"),"bar":String(localized:"Bar"),"hotel":String(localized:"Hotel"),"shop":String(localized:"Tienda"),"museum":String(localized:"Museo"),"park":String(localized:"Parque"),"beach":String(localized:"Playa"),"health":String(localized:"Salud"),"transport":String(localized:"Transporte")][category]
    }
    var coordinate:CLLocationCoordinate2D? { spot.map { CLLocationCoordinate2D(latitude:$0.lat,longitude:$0.lon) } }
    var reachable:Bool { spot != nil || address != nil }
    var call:URL? {
        guard let phone else { return nil }
        let digits = phone.filter { $0.isASCII && ($0.isNumber || $0 == "+") }
        return digits.count >= 3 ? URL(string:"tel:\(digits)") : nil
    }
}

/// The map with numbered pins. A pin and its row in the list light up together.
private struct Pins:View {
    let places:[Places.Place]
    @Binding var chosen:Int?
    @Binding var camera:MapCameraPosition
    var moves = true
    /// The way to draw and where it starts, both only when there is one.
    var way:Way?
    var origin:Places.Origin?
    var body:some View {
        Map(position:$camera,interactionModes:moves ? [.pan,.zoom] : []) {
            if let way {
                // A wider line of the ground under it keeps it apart from the streets.
                MapPolyline(way.line).stroke(Color(.systemBackground),style:StrokeStyle(lineWidth:9,lineCap:.round,lineJoin:.round))
                MapPolyline(way.line).stroke(Color.primary,style:StrokeStyle(lineWidth:5,lineCap:.round,lineJoin:.round))
                if let origin {
                    Annotation(origin.name ?? "",coordinate:origin.spot.coordinate) {
                        Circle().fill(Color(.systemBackground)).strokeBorder(Color(.label),lineWidth:4).frame(width:18,height:18)
                            .accessibilityLabel(origin.name.map { String(localized:"Salida: \($0)") } ?? String(localized:"Salida"))
                    }
                    .annotationTitles(.visible)
                }
            }
            ForEach(places) { place in
                if let coordinate = place.coordinate {
                    Annotation(place.name,coordinate:coordinate) {
                        let on = chosen == place.id
                        Button { chosen = on ? nil : place.id } label: {
                            Text("\(place.id)").font(.footnote.weight(.bold).monospacedDigit()).foregroundStyle(on ? Color(.label) : Color(.systemBackground))
                                .frame(width:28,height:28).background(on ? Color(.systemBackground) : Color(.label),in:.circle)
                                .overlay(Circle().strokeBorder(on ? Color(.label) : Color(.systemBackground),lineWidth:2))
                                .scaleEffect(on ? 1.3 : 1).frame(width:40,height:40).contentShape(.circle)
                        }
                        .buttonStyle(.plain).accessibilityLabel("\(place.id), \(place.name)").accessibilityAddTraits(on ? .isSelected : [])
                    }
                    .annotationTitles(on(place) ? .automatic : .hidden)
                }
            }
        }
        .mapStyle(.standard(pointsOfInterest:.excludingAll))
    }
    private func on(_ place:Places.Place) -> Bool { chosen == place.id }
}

extension Spot {
    var coordinate:CLLocationCoordinate2D { CLLocationCoordinate2D(latitude:lat,longitude:lon) }
}
/// One trip to ask for.
private nonisolated struct Leg:Hashable, Sendable {
    let from:Spot, to:Spot
    var by:Places.Travel
    var other:Leg { Leg(from:from,to:to,by:by == .walk ? .drive : .walk) }
}
private struct Way {
    let line:MKPolyline, seconds:Double, meters:Double
    /// All of it and both ends, with room around.
    let frame:MKMapRect
}
/// The ways already asked, until the app closes.
@MainActor @Observable private final class Ways {
    static let shared = Ways()
    private(set) var found = [Leg:Way]()
    private(set) var failed = Set<Leg>()
    /// Whether there is a way. A request that is no longer wanted is cancelled with its task.
    func load(_ leg:Leg) async -> Bool {
        if found[leg] != nil { return true }
        failed.remove(leg)
        let request = MKDirections.Request()
        request.source = item(leg.from); request.destination = item(leg.to)
        request.transportType = leg.by == .walk ? .walking : .automobile
        nonisolated(unsafe) let asked = MKDirections(request:request)
        let route = await withTaskCancellationHandler { try? await asked.calculate().routes.first } onCancel: { asked.cancel() }
        guard !Task.isCancelled else { return false }
        guard let route else { failed.insert(leg); return false }
        var frame = route.polyline.boundingMapRect
        for spot in [leg.from,leg.to] { frame = frame.union(MKMapRect(origin:MKMapPoint(spot.coordinate),size:MKMapSize(width:0,height:0))) }
        // A walk of a few steps must not end up inside one roof.
        let least = 300*MKMapPointsPerMeterAtLatitude(leg.to.lat)
        frame = frame.insetBy(dx:-Swift.max(frame.width*0.18,(least-frame.width)/2),dy:-Swift.max(frame.height*0.22,(least-frame.height)/2))
        found[leg] = Way(line:route.polyline,seconds:route.expectedTravelTime,meters:route.distance,frame:frame)
        return true
    }
    private func item(_ spot:Spot) -> MKMapItem { MKMapItem(location:CLLocation(latitude:spot.lat,longitude:spot.lon),address:nil) }
}

/// The way of a block as it stands: to the chosen place, or to the first one on the map.
@MainActor private struct Trip {
    let leg:Leg?
    /// The one that was on screen: it stays while the next one is asked, so nothing jumps.
    let last:Leg?
    init(_ places:Places,chosen:Int?,by:Places.Travel,last:Leg?) {
        let target = chosen.map { id in places.places.first { $0.id == id } } ?? places.places.first { $0.spot != nil }
        leg = places.from.flatMap { from in target?.spot.map { Leg(from:from.spot,to:$0,by:by) } }
        self.last = last
    }
    var arrived:Way? { leg.flatMap { Ways.shared.found[$0] } }
    var failed:Bool { leg.map { Ways.shared.failed.contains($0) } ?? false }
    var drawn:Way? { leg == nil || failed ? nil : arrived ?? last.flatMap { Ways.shared.found[$0] } }
    /// Also when only the other way of going was found: there has to be a way back to it.
    var pill:Bool { drawn != nil || leg.map { Ways.shared.found[$0.other] != nil } ?? false }
    /// What the camera follows.
    var stage:Stage { Stage(leg:leg,arrived:arrived != nil,failed:failed) }
    nonisolated struct Stage:Equatable { let leg:Leg?, arrived:Bool, failed:Bool }
}

/// Minutes and distance, and the choice between car and feet.
private struct TripPill:View {
    let trip:Trip
    let name:String?
    @Binding var by:Places.Travel
    @Environment(\.accessibilityReduceMotion) private var reduced
    var body:some View {
        HStack(spacing:8) {
            HStack(spacing:0) {
                way(.drive,"car",String(localized:"En coche"))
                way(.walk,"figure.walk",String(localized:"A pie"))
            }
            .background(.primary.opacity(0.07),in:.capsule)
            if let way = trip.failed ? nil : trip.drawn {
                let text = tripText(seconds:way.seconds,meters:way.meters)
                Text(text).monospacedDigit().padding(.trailing,10).lineLimit(1).minimumScaleFactor(0.7).contentTransition(.numericText())
                    .opacity(trip.arrived == nil ? 0.4 : 1)
                    .accessibilityLabel(trip.arrived == nil ? String(localized:"Calculando la ruta") : "\(by == .walk ? String(localized:"A pie") : String(localized:"En coche"))\(name.map { String(localized:" hasta \($0)") } ?? ""): \(text)")
            }
        }
        .font(.subheadline.weight(.semibold)).foregroundStyle(Color.ink)
        .padding(5)
        .glassEffect(.regular,in:.capsule)
        // It floats over a map of a fixed height.
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .sensoryFeedback(.selection,trigger:by)
    }
    private func way(_ travel:Places.Travel,_ symbol:String,_ label:String) -> some View {
        Button { withAnimation(reduced ? nil : .snap) { by = travel } } label: {
            Image(systemName:symbol).frame(width:40,height:34)
                .background { if by == travel { Capsule().fill(Color(.systemBackground)).padding(2) } }.contentShape(.capsule)
        }
        .buttonStyle(.plain).accessibilityLabel(label).accessibilityAddTraits(by == travel ? .isSelected : [])
    }
}

/// The dot says it in colour and the words in ink.
private struct OpenLine:View {
    let week:Week?, utc:Double?
    var body:some View {
        if week != nil && utc != nil {
            TimelineView(.everyMinute) { clock in
                if let state = openNow(week,utc:utc,at:clock.date) {
                    HStack(alignment:.firstTextBaseline,spacing:6) {
                        Image(systemName:"circle.fill").font(.system(size:8)).foregroundStyle(state.open ? AnyShapeStyle(.green) : AnyShapeStyle(.secondary)).accessibilityHidden(true)
                        Text(state.text).foregroundStyle(Color.ink)
                    }
                    .accessibilityElement(children:.combine)
                }
            }
        }
    }
}

/// What a place opens under its row.
private struct PlaceDetails:View {
    let place:Places.Place
    var body:some View {
        VStack(alignment:.leading,spacing:10) {
            if let image = place.image { Picture(url:image).frame(maxWidth:.infinity).frame(height:160).clipShape(.rect(cornerRadius:Radius.inner,style:.continuous)) }
            OpenLine(week:place.week,utc:place.utc).font(.subheadline.weight(.medium))
            if let week = place.week {
                TimelineView(.everyMinute) { clock in
                    // Without the zone of the place nobody knows which day it is there.
                    let today = place.utc.map { Week.today(utc:$0,at:clock.date) }
                    Grid(alignment:.leadingFirstTextBaseline,horizontalSpacing:16,verticalSpacing:4) {
                        ForEach(week.lines) { line in
                            let on = today.map { (line.first...line.last).contains($0) } ?? false
                            GridRow {
                                Text(line.days).foregroundStyle(on ? .primary : .secondary).accessibilityLabel(line.spoken+(on ? String(localized:", hoy") : ""))
                                Text(line.hours).monospacedDigit().accessibilityHidden(true)
                            }
                            .fontWeight(on ? .semibold : .regular)
                        }
                    }
                    .font(.caption)
                }
            }
            if let address = place.address { Text(address).font(.caption).foregroundStyle(.secondary) }
            if let note = place.note { Text(note).font(.caption).italic() }
        }
        .frame(maxWidth:.infinity,alignment:.leading)
    }
}

struct PlacesBlock:View {
    let places:Places
    @State private var chosen:Int?
    @State private var camera = MapCameraPosition.automatic
    @State private var full = false
    @State private var seen = false
    /// The way of going the user picked; before that, the answer's.
    @State private var picked:Places.Travel?
    @State private var last:Leg?
    @Environment(\.accessibilityReduceMotion) private var reduced
    private var by:Binding<Places.Travel> { Binding { picked ?? places.by } set: { picked = $0 } }
    private var trip:Trip { Trip(places,chosen:chosen,by:by.wrappedValue,last:last) }
    private var mapped:Bool { places.places.contains { $0.spot != nil } }
    var body:some View {
        VStack(alignment:.leading,spacing:10) {
            BlockTitle(title:places.title)
            VStack(spacing:0) {
                if mapped {
                    // The map is the dearest thing in an answer: it is made the first time it is looked at.
                    let trip = trip
                    Color.primary.opacity(0.06).frame(height:220)
                        .overlay {
                            if seen {
                                // Above, where no name of a mark hangs under it; the camera keeps clear of the pill.
                                Pins(places:places.places,chosen:$chosen,camera:$camera,moves:false,way:trip.drawn,origin:places.from)
                                    .safeAreaPadding(.top,trip.pill ? 48 : 0)
                            }
                        }
                        .overlay(alignment:.topLeading) { if trip.pill { TripPill(trip:trip,name:name(trip),by:by).padding(8).transition(.opacity) } }
                        .onScrollVisibilityChange(threshold:0.05) { if $0 { seen = true } }
                        .overlay(alignment:.topTrailing) {
                            Button { full = true } label: { Image(systemName:"arrow.up.left.and.arrow.down.right").font(.footnote.weight(.semibold)).frame(width:40,height:40) }
                                .buttonStyle(.plain).glassEffect(.regular.interactive(),in:.circle).padding(8).accessibilityLabel("Ampliar el mapa")
                        }
                }
                ForEach(places.places) { place in
                    if place.id != places.places.first?.id || mapped { Divider() }
                    Row(place:place,chosen:chosen == place.id,open:chosen == place.id || places.places.count == 1) { choose(chosen == place.id ? nil : place.id) }
                }
            }
            .surface()
            PhotoAsks(urls:places.places.compactMap(\.image))
            Left(count:places.left)
        }
        .animation(reduced ? nil : .spring(duration:0.4),value:chosen)
        .sensoryFeedback(.selection,trigger:chosen) { $1 != nil }
        // Asked once the map is looked at; the full one asks for itself while it covers this.
        .task(id:seen && !full ? trip.leg : nil) {
            guard seen, !full, let leg = trip.leg else { return }
            if await Ways.shared.load(leg) { withAnimation(reduced ? nil : .spring(duration:0.45)) { last = leg } }
        }
        .onChange(of:trip.stage,initial:true) { _,stage in
            let trip = trip
            withAnimation(reduced ? nil : .spring(duration:0.6)) {
                if let way = trip.arrived { camera = .rect(way.frame) } else if stage.failed { look(chosen) }
            }
        }
        #if DEBUG
        .task { if Demo.open("map") { try? await Task.sleep(for:.seconds(2)); chosen = 1; full = true } }
        #endif
        .fullScreenCover(isPresented:$full) { FullMap(places:places,chosen:$chosen,by:by,last:$last) }
    }
    private func name(_ trip:Trip) -> String? { places.places.first { $0.spot == trip.leg?.to }?.name }
    private func look(_ id:Int?) {
        if let coordinate = places.places.first(where:{ $0.id == id })?.coordinate { camera = .region(MKCoordinateRegion(center:coordinate,latitudinalMeters:700,longitudinalMeters:700)) }
        else { camera = .automatic }
    }
    private func choose(_ id:Int?) {
        chosen = id
        let trip = trip
        withAnimation(reduced ? nil : .spring(duration:0.45)) {
            // With a way to show, the camera frames it when it is there instead of going to the place first.
            if let way = trip.arrived { camera = .rect(way.frame) } else if trip.leg == nil || trip.failed { look(id) }
        }
    }

    private struct Row:View {
        let place:Places.Place
        let chosen:Bool, open:Bool
        let tap:() -> Void
        var body:some View {
            VStack(alignment:.leading,spacing:8) {
                Button(action:tap) {
                    HStack(alignment:.top,spacing:12) {
                        Text("\(place.id)").font(.footnote.weight(.bold).monospacedDigit()).foregroundStyle(chosen ? Color(.systemBackground) : Color(.label))
                            .frame(minWidth:26,minHeight:26).background(chosen ? AnyShapeStyle(Color(.label)) : AnyShapeStyle(.primary.opacity(0.09)),in:.circle)
                        VStack(alignment:.leading,spacing:3) {
                            Text(place.name).font(.subheadline.weight(.semibold))
                            // What is known of its timetable says more than the words of a model.
                            let facts = [place.kind,place.price,place.week != nil && place.utc != nil ? nil : place.hours].compactMap { $0 }
                            FlowLayout(spacing:8) {
                                if let rating = place.rating { Stars(rating:rating,reviews:place.reviews) }
                                if !facts.isEmpty { Text(facts.joined(separator:" · ")).foregroundStyle(.secondary) }
                            }
                            .font(.caption)
                            // Open, the details say these in full.
                            if !open, let address = place.address { Text(address).font(.caption).foregroundStyle(.secondary) }
                            if !open, let note = place.note { Text(note).font(.caption).italic() }
                        }
                        .multilineTextAlignment(.leading).frame(maxWidth:.infinity,alignment:.leading)
                        if !open, let image = place.image { Picture(url:image,wide:false).frame(width:60,height:60).clipShape(.rect(cornerRadius:12,style:.continuous)) }
                    }
                    .contentShape(.rect)
                }
                .buttonStyle(.plain).accessibilityAddTraits(chosen ? .isSelected : []).accessibilityValue(open ? String(localized:"detalle abierto") : "")
                if open { PlaceDetails(place:place).padding(.leading,38).transition(.opacity) }
                PlaceActions(place:place).padding(.leading,38)
            }
            .padding(14).background(.primary.opacity(chosen ? 0.05 : 0))
        }
    }

    private struct FullMap:View {
        let places:Places
        @Binding var chosen:Int?
        @Binding var by:Places.Travel
        @Binding var last:Leg?
        @State private var camera = MapCameraPosition.automatic
        @Environment(\.dismiss) private var dismiss
        @Environment(\.accessibilityReduceMotion) private var reduced
        private var trip:Trip { Trip(places,chosen:chosen,by:by,last:last) }
        private var target:Places.Place? { places.places.first { $0.id == chosen } ?? places.places.first { $0.spot != nil } }
        private func glass(_ symbol:String) -> some View { Image(systemName:symbol).font(.body.weight(.semibold)).foregroundStyle(Color.ink).frame(width:44,height:44).contentShape(.circle).glassEffect(.regular.interactive(),in:.circle) }
        var body:some View {
            let trip = trip
            Pins(places:places.places,chosen:$chosen,camera:$camera,way:trip.drawn,origin:places.from)
                .task(id:trip.leg) {
                    guard let leg = self.trip.leg else { return }
                    if await Ways.shared.load(leg) { withAnimation(reduced ? nil : .spring(duration:0.45)) { last = leg } }
                }
                .onChange(of:trip.stage,initial:true) {
                    if let way = self.trip.arrived { withAnimation(reduced ? nil : .spring(duration:0.6)) { camera = .rect(way.frame) } }
                }
                .mapControls { MapCompass(); MapScaleView() }
                .overlay(alignment:.topLeading) {
                    Button { dismiss() } label: { Image(systemName:"xmark").font(.body.weight(.semibold)).frame(width:44,height:44) }
                        .buttonStyle(.plain).glassEffect(.regular.interactive(),in:.circle).padding(16).accessibilityLabel("Cerrar")
                }
                .overlay(alignment:.topTrailing) {
                    VStack(spacing:10) {
                        // The way that is drawn, or the place that is chosen.
                        if let target { MapAppMenu { trip.drawn != nil ? $0.way(to:target,from:places.from?.spot,by:by) : $0.see(target) } mark: { glass("arrow.up.forward.app") }.accessibilityLabel("Abrir en la app de mapas") }
                        Button { chosen = nil; withAnimation(reduced ? nil : .spring(duration:0.6)) { camera = .automatic } } label: { glass("arrow.down.left.and.arrow.up.right.rectangle") }
                            .buttonStyle(.plain).accessibilityLabel("Ver todo")
                    }
                    .padding(16)
                }
                .safeAreaInset(edge:.bottom) {
                    VStack(spacing:0) {
                        if trip.pill { TripPill(trip:trip,name:places.places.first { $0.spot == trip.leg?.to }?.name,by:$by).padding(.bottom,4) }
                        if let place = places.places.first(where:{ $0.id == chosen }) {
                            VStack(alignment:.leading,spacing:8) {
                                HStack(alignment:.top,spacing:12) {
                                    VStack(alignment:.leading,spacing:4) {
                                        Text("\(place.id). \(place.name)").font(.headline)
                                        OpenLine(week:place.week,utc:place.utc).font(.subheadline.weight(.medium))
                                        if let address = place.address { Text(address).font(.subheadline).foregroundStyle(.secondary) }
                                    }
                                    .frame(maxWidth:.infinity,alignment:.leading)
                                    if let image = place.image { Picture(url:image,wide:false).frame(width:72,height:72).clipShape(.rect(cornerRadius:12,style:.continuous)) }
                                }
                                PlaceActions(place:place)
                            }
                            .padding(16).frame(maxWidth:520,alignment:.leading).glassEffect(.regular,in:.rect(cornerRadius:28)).padding(12)
                            .transition(.move(edge:.bottom).combined(with:.opacity))
                        }
                    }
                }
                .animation(reduced ? nil : .spring(duration:0.35),value:chosen)
        }
    }
}

/// An app of maps. Apple's is always there, or its page; the others are offered only when the phone has them.
enum MapApp:CaseIterable, Identifiable {
    case apple, google, waze
    var id:Self { self }
    var name:String { switch self { case .apple: String(localized:"Mapas"); case .google: "Google Maps"; case .waze: "Waze" } }
    static var here:[MapApp] { allCases.filter { app in
        switch app {
        case .apple: true
        case .google: UIApplication.shared.canOpenURL(URL(string:"comgooglemaps://")!)
        case .waze: UIApplication.shared.canOpenURL(URL(string:"waze://")!)
        }
    } }
    private func link(_ base:String,_ items:[(String,String?)]) -> URL? {
        var parts = URLComponents(string:base)
        parts?.queryItems = items.compactMap { name,value in value.map { URLQueryItem(name:name,value:$0) } }
        return parts?.url
    }
    /// The way to a place, from where the answer starts or from where one is.
    func way(to place:Places.Place,from:Spot? = nil,by:Places.Travel? = nil) -> URL? {
        guard let to = place.spot.map({ "\($0.lat),\($0.lon)" }) ?? place.address.map({ "\(place.name), \($0)" }) else { return nil }
        let start = from.map { "\($0.lat),\($0.lon)" }
        return switch self {
        case .apple: link("https://maps.apple.com/",[("saddr",start),("daddr",to),("q",place.spot == nil ? nil : place.name),("dirflg",by.map { $0 == .walk ? "w" : "d" })])
        case .google: link("comgooglemaps://",[("saddr",start),("daddr",to),("directionsmode",by.map { $0 == .walk ? "walking" : "driving" })])
        // It only goes by car and from where one is.
        case .waze: link("waze://",[(place.spot == nil ? "q" : "ll",to),("navigate","yes")])
        }
    }
    /// The place on its map.
    func see(_ place:Places.Place) -> URL? {
        guard let at = place.spot.map({ "\($0.lat),\($0.lon)" }) else { return way(to:place) }
        return switch self {
        case .apple: link("https://maps.apple.com/",[("ll",at),("q",place.name)])
        case .google: link("comgooglemaps://",[("q",at),("zoom","16")])
        case .waze: link("waze://",[("ll",at)])
        }
    }
}
/// Goes straight to the only app of maps, or asks which one.
struct MapAppMenu<Mark:View>:View {
    let link:(MapApp) -> URL?
    @ViewBuilder let mark:Mark
    var body:some View {
        let apps = MapApp.here.filter { link($0) != nil }
        if apps.count > 1 {
            Menu { ForEach(apps) { app in Button(app.name) { open(app) } } } label: { mark }.buttonStyle(.plain)
        } else if let app = apps.first { Button { open(app) } label: { mark }.buttonStyle(.plain) }
    }
    private func open(_ app:MapApp) { if let url = link(app) { UIApplication.shared.open(url) } }
}

/// Only what there is something for.
private struct PlaceActions:View {
    let place:Places.Place
    @Environment(\.openURL) private var open
    var body:some View {
        if place.reachable || place.call != nil || place.url != nil {
            FlowLayout(spacing:8) {
                if place.reachable { MapAppMenu { $0.way(to:place) } mark: { mark("Cómo llegar","arrow.triangle.turn.up.right.diamond") } }
                if let url = place.call { chip("Llamar","phone") { UIApplication.shared.open(url) } }
                if let url = place.url { chip("Web","safari") { open(url) } }
            }
        }
    }
    private func chip(_ title:LocalizedStringKey,_ symbol:String,_ action:@escaping () -> Void) -> some View {
        Button(action:action) { mark(title,symbol) }.buttonStyle(.plain)
    }
    private func mark(_ title:LocalizedStringKey,_ symbol:String) -> some View {
        Label(title,systemImage:symbol).font(.caption.weight(.semibold)).foregroundStyle(Color.ink).padding(.horizontal,12).frame(minHeight:34)
            .background(.primary.opacity(0.07),in:.capsule).contentShape(.capsule)
    }
}

// MARK: Cards

struct CardsBlock:View {
    let cards:Cards
    @ScaledMetric(relativeTo:.body) private var wide = 232.0
    var body:some View {
        VStack(alignment:.leading,spacing:10) {
            BlockTitle(title:cards.title)
            ScrollView(.horizontal,showsIndicators:false) {
                // All as tall as the tallest, so they compare at a glance.
                HStack(alignment:.top,spacing:10) { ForEach(cards.cards) { card in Card(card:card,pictures:cards.cards.contains { $0.image != nil }).frame(width:min(wide,330)).frame(maxHeight:.infinity,alignment:.top).surface() } }
                    .fixedSize(horizontal:false,vertical:true).scrollTargetLayout()
            }
            .scrollTargetBehavior(.viewAligned).scrollClipDisabled()
            Left(count:cards.left)
        }
    }
    private struct Card:View {
        let card:Cards.Card
        let pictures:Bool
        @Environment(\.openURL) private var open
        var body:some View {
            VStack(alignment:.leading,spacing:0) {
                if pictures { Group { if let image = card.image { Picture(url:image) } else { Color.primary.opacity(0.06) } }.frame(height:130).clipped() }
                VStack(alignment:.leading,spacing:8) {
                    if let badge = card.badge { Text(badge).font(.caption2.weight(.bold)).foregroundStyle(Color(.systemBackground)).padding(.horizontal,8).padding(.vertical,3).background(Color(.label),in:.capsule) }
                    VStack(alignment:.leading,spacing:2) {
                        Text(card.title).font(.headline)
                        if let subtitle = card.subtitle { Text(subtitle).font(.caption).foregroundStyle(.secondary) }
                    }
                    if card.price != nil || card.before != nil || card.rating != nil {
                        HStack(alignment:.firstTextBaseline,spacing:6) {
                            if let price = card.price { Text(price).font(.title3.weight(.semibold)).monospacedDigit() }
                            if let before = card.before { Text(before).font(.footnote).strikethrough().foregroundStyle(.secondary).accessibilityLabel("Antes \(before)") }
                            Spacer(minLength:0)
                            if let rating = card.rating { Stars(rating:rating).font(.caption) }
                        }
                    }
                    ForEach(card.facts,id:\.self) { fact in
                        Divider()
                        HStack(alignment:.firstTextBaseline) { Text(fact.name).foregroundStyle(.secondary); Spacer(minLength:8); Text(fact.value).fontWeight(.medium).multilineTextAlignment(.trailing) }.font(.caption).accessibilityElement(children:.combine)
                    }
                    if let url = card.url {
                        Spacer(minLength:0)
                        Button("Ver") { open(url) }.buttonStyle(Pill()).accessibilityLabel("Ver \(card.title)")
                    }
                }
                .padding(14)
            }
        }
    }
}

// MARK: Timeline

struct TimelineBlock:View {
    let timeline:Timeline
    var body:some View {
        VStack(alignment:.leading,spacing:10) {
            BlockTitle(title:timeline.title)
            VStack(alignment:.leading,spacing:0) {
                ForEach(timeline.steps) { step in
                    HStack(alignment:.top,spacing:12) {
                        VStack(spacing:4) {
                            Image(systemName:step.done ? "checkmark.circle.fill" : "circle").font(.subheadline)
                            if step.id != timeline.steps.last?.id { Capsule().fill(.primary.opacity(0.18)).frame(width:2).frame(maxHeight:.infinity) }
                        }
                        .accessibilityHidden(true)
                        VStack(alignment:.leading,spacing:3) {
                            if let time = step.time { Text(time).font(.caption.weight(.semibold).monospacedDigit()).foregroundStyle(.secondary) }
                            Text(step.title).font(.subheadline.weight(.semibold)).foregroundStyle(step.done ? .secondary : .primary)
                            if let detail = step.detail { Text(detail).font(.footnote).foregroundStyle(.secondary) }
                        }
                        .padding(.bottom,step.id == timeline.steps.last?.id ? 0 : 16).frame(maxWidth:.infinity,alignment:.leading)
                        .accessibilityElement(children:.combine).accessibilityValue(step.done ? String(localized:"hecho") : "")
                        if let spot = step.spot, let url = URL(string:"https://maps.apple.com/?ll=\(spot.lat),\(spot.lon)&q=\(step.title.addingPercentEncoding(withAllowedCharacters:.alphanumerics) ?? "")") {
                            Button { UIApplication.shared.open(url) } label: { Image(systemName:"map").font(.footnote.weight(.semibold)).frame(width:36,height:36).background(.primary.opacity(0.07),in:.circle) }
                                .buttonStyle(.plain).accessibilityLabel("Ver \(step.title) en Mapas")
                        }
                    }
                }
            }
            .card()
            Left(count:timeline.left)
        }
    }
}

// MARK: Weather

/// What the weather was when it was looked at, and the days that came with it. It is a snapshot: reopened later it says the same.
struct WeatherBlock:View {
    let weather:Weather
    @Environment(\.dynamicTypeSize) private var type
    var body:some View {
        VStack(alignment:.leading,spacing:12) {
            HStack(alignment:.firstTextBaseline,spacing:6) {
                Image(systemName:"mappin.and.ellipse").font(.footnote).foregroundStyle(Color.ink2).accessibilityHidden(true)
                Text(weather.location).font(.subheadline.weight(.semibold)).fixedSize(horizontal:false,vertical:true)
                Spacer(minLength:8)
                if let time = weather.asOf { Text(time).font(.caption).foregroundStyle(Color.ink2).multilineTextAlignment(.trailing) }
            }
            // The condition takes a line of its own when there is no room beside the figure.
            ViewThatFits(in:.horizontal) {
                HStack(spacing:16) { now; said }
                VStack(alignment:.leading,spacing:6) { now; said }
            }
            if !weather.days.isEmpty {
                let scale = weather.scale
                VStack(spacing:0) {
                    ForEach(weather.days) { day in
                        Rectangle().fill(Color.line).frame(height:1)
                        row(day,scale).padding(.vertical,9)
                    }
                }
                .padding(.bottom,-9)
            }
        }
        .monospacedDigit().card()
    }
    private var now:some View {
        HStack(spacing:10) {
            Image(systemName:Weather.symbol(icon:weather.icon,condition:weather.condition)).font(.system(size:32)).frame(minWidth:40).accessibilityHidden(true)
            Text(Figures.number(weather.temp,2)+weather.unit).font(.largeTitle.weight(.medium)).lineLimit(1).fixedSize()
        }
    }
    private var said:some View {
        VStack(alignment:.leading,spacing:2) {
            Text(weather.condition).font(.subheadline.weight(.medium)).fixedSize(horizontal:false,vertical:true)
            extremes(weather.min,weather.max)
        }
    }
    /// Even one alone says which it is, so a high is never taken for a low.
    @ViewBuilder private func extremes(_ low:Double?,_ high:Double?) -> some View {
        if low != nil || high != nil {
            HStack(spacing:12) {
                if let low { reading("Mín.",low) }
                if let high { reading("Máx.",high) }
            }
            .font(.caption)
        }
    }
    private func reading(_ name:LocalizedStringKey,_ value:Double) -> some View {
        HStack(spacing:4) { Text(name).foregroundStyle(Color.ink2); Text(Weather.degrees(value)).fontWeight(.medium) }.fixedSize()
    }
    private func row(_ day:Weather.Day,_ scale:ClosedRange<Double>?) -> some View {
        (type.isAccessibilitySize ? AnyLayout(VStackLayout(alignment:.leading,spacing:6)) : AnyLayout(HStackLayout(spacing:10))) {
            HStack(spacing:10) {
                Image(systemName:Weather.symbol(icon:day.icon,condition:day.condition)).font(.body).frame(width:26).accessibilityHidden(true)
                VStack(alignment:.leading,spacing:1) {
                    Text(day.day).font(.footnote.weight(.medium)).lineLimit(1)
                    if let condition = day.condition { Text(condition).font(.caption2).foregroundStyle(Color.ink2).lineLimit(2) }
                }
            }
            .frame(maxWidth:.infinity,alignment:.leading)
            if let low = day.min, let high = day.max, let scale {
                HStack(spacing:7) {
                    Text(Weather.degrees(low)).foregroundStyle(Color.ink2).frame(minWidth:36,alignment:.trailing)
                    Spread(low:(low-scale.lowerBound)/(scale.upperBound-scale.lowerBound),high:(high-scale.lowerBound)/(scale.upperBound-scale.lowerBound)).frame(minWidth:44)
                    Text(Weather.degrees(high)).fontWeight(.semibold).frame(minWidth:36,alignment:.leading)
                }
                .font(.caption).frame(maxWidth:.infinity)
                .accessibilityElement(children:.ignore).accessibilityLabel("Mín. \(Weather.degrees(low)), máx. \(Weather.degrees(high))")
            } else { extremes(day.min,day.max) }
        }
        .accessibilityElement(children:.combine)
    }
    /// The warm and the cold of a day inside those of all of them.
    private struct Spread:View {
        let low:Double, high:Double
        var body:some View {
            GeometryReader { box in
                Capsule().fill(Color.primary.opacity(0.09))
                Capsule().fill(Color.primary.opacity(0.62)).frame(width:max(5,box.size.width*(high-low)))
                    .offset(x:min(box.size.width*low,box.size.width-5))
            }
            .frame(height:5)
        }
    }
}

// MARK: Ask

/// Questions answered by touching, one at a time. The last button sends the answer and leaves what is half written in the field as
/// it is; then the card folds into what was answered, and touching it asks again.
struct AskBlock:View {
    let form:Form
    @Environment(Store.self) private var store
    @Environment(\.talkID) private var talk
    @Environment(\.itemID) private var item
    @Environment(\.followed) private var followed
    @Environment(\.say) private var say
    @Environment(\.accessibilityReduceMotion) private var reduced
    @State private var sending = false
    /// Which way the last question left.
    @State private var ahead = true
    @FocusState private var typing:Bool
    @ScaledMetric(relativeTo:.subheadline) private var badge = 26.0
    private nonisolated struct Key:Hashable { let talk:String, item:String, form:Form }
    /// Kept in the store: the block is rebuilt when it scrolls far away, and what was touched must still be there.
    private var key:Int { Key(talk:talk,item:item,form:form).hashValue }
    private var answers:Form.Answers { get { store.forms[key] ?? .init() } nonmutating set { store.forms[key] = newValue } }
    /// What went out after it, from here or from anywhere else.
    private var gone:String? { answers.again ? nil : answers.sent ?? followed }
    var body:some View {
        Group {
            if let gone { folded(form.heard(gone)).transition(.opacity) } else { open.transition(.opacity) }
        }
        .animation(reduced ? nil : .snap,value:gone == nil)
        .sensoryFeedback(.selection,trigger:answers.said)
        .onAppear {
            // What was touched while the answer was still being written comes along once it is a message.
            let draft = Key(talk:talk,item:"",form:form).hashValue
            if !item.isEmpty, followed == nil, store.forms[key] == nil, let touched = store.forms[draft] { store.forms[key] = touched; store.forms[draft] = nil }
        }
        #if DEBUG
        // The first option of each and, with `answer`, out it goes.
        .task {
            guard followed == nil, Demo.open("range") || Demo.open("answer") else { return }
            try? await Task.sleep(for:.seconds(2))
            for field in form.fields where !field.options.isEmpty { answers.said[field.id] = .chosen([0]) }
            go(form.fields.firstIndex { $0.kind == .range } ?? form.fields.count-1)
            if Demo.open("answer") { try? await Task.sleep(for:.seconds(1)); send(form.compose(answers)) }
        }
        #endif
    }

    // MARK: Open

    private var page:Int { min(answers.page,form.fields.count-1) }
    private var open:some View {
        let field = form.fields[page], last = page == form.fields.count-1, blank = form.words(field,answers) == nil, words = last ? form.compose(answers) : ""
        return VStack(alignment:.leading,spacing:14) {
            HStack(alignment:.top,spacing:8) {
                VStack(alignment:.leading,spacing:3) {
                    if let title = form.title { Text(title).font(.caption).foregroundStyle(Color.ink2) }
                    Text(field.asked).font(.headline).id(page).transition(.opacity)
                }
                .fixedSize(horizontal:false,vertical:true).accessibilityElement(children:.combine).accessibilityAddTraits(.isHeader)
                Spacer(minLength:0)
                if form.fields.count > 1 { turner }
            }
            input(field).id(page).transition(reduced ? .opacity : .asymmetric(insertion:.offset(x:ahead ? 24 : -24).combined(with:.opacity),removal:.opacity))
            Button { if last { send(words) } else { go(page+1) } } label: {
                Text(last ? form.send : blank ? String(localized:"Omitir") : String(localized:"Siguiente")).frame(maxWidth:.infinity)
            }
            .buttonStyle(Pill(filled:last || !blank)).disabled(last && (words.isEmpty || sending || say == nil))
        }
        .card()
    }
    private var turner:some View {
        HStack(spacing:0) {
            arrow("chevron.left",String(localized:"Pregunta anterior"),page > 0) { go(page-1) }
            Text("\(page+1) de \(form.fields.count)").font(.caption.monospacedDigit()).foregroundStyle(Color.ink2).fixedSize()
            arrow("chevron.right",String(localized:"Pregunta siguiente"),page < form.fields.count-1) { go(page+1) }
        }
        .padding(.top,-8).padding(.trailing,-10)
    }
    private func arrow(_ symbol:String,_ label:String,_ on:Bool,_ action:@escaping () -> Void) -> some View {
        Button(action:action) { Image(systemName:symbol).font(.footnote.weight(.semibold)).foregroundStyle(Color.ink).opacity(on ? 1 : 0.25).frame(width:36,height:36).contentShape(.rect) }
            .buttonStyle(.plain).disabled(!on).accessibilityLabel(label)
    }
    private func go(_ to:Int) {
        guard form.fields.indices.contains(to), to != page else { return }
        ahead = to > page; typing = false
        withAnimation(reduced ? .easeOut(duration:0.15) : .snap) { answers.page = to }
    }
    private func send(_ words:String) {
        guard let say, !sending, !words.isEmpty else { return }
        typing = false; sending = true
        let before = answers
        answers.sent = words; answers.again = false; answers.page = 0
        Task {
            // Not taken: the question comes back as it was.
            if !(await say.send(words)) { answers = before }
            sending = false
        }
    }
    private func choose(_ field:Form.Field,_ place:Int) {
        guard case .chosen(var places) = answers.said[field.id] ?? field.start else { return }
        withAnimation(reduced ? nil : .snappy(duration:0.2)) {
            if field.kind == .many { places.formSymmetricDifference([place]) } else { places = places == [place] ? [] : [place]; answers.other[field.id] = nil }
            answers.said[field.id] = .chosen(places)
        }
        guard field.kind == .one, !places.isEmpty, page < form.fields.count-1 else { return }
        // A moment to see what was chosen.
        let from = page
        Task {
            try? await Task.sleep(for:.milliseconds(180))
            if page == from, answers.said[field.id] == .chosen([place]) { go(from+1) }
        }
    }
    @ViewBuilder private func input(_ field:Form.Field) -> some View {
        switch field.kind {
        case .one, .many:
            let chosen:Set<Int> = if case .chosen(let places) = answers.said[field.id] ?? field.start { places } else { [] }
            VStack(spacing:4) {
                ForEach(field.options.indices,id:\.self) { i in
                    let on = chosen.contains(i), why = field.details[i]
                    Button { choose(field,i) } label: {
                        row(number:i+1,on:on,many:field.kind == .many) {
                            VStack(alignment:.leading,spacing:2) {
                                Text(field.options[i]).font(.subheadline.weight(.medium))
                                if !why.isEmpty { Text(why).font(.caption).foregroundStyle(Color.ink2) }
                            }
                            .multilineTextAlignment(.leading).frame(maxWidth:.infinity,alignment:.leading)
                        }
                    }
                    .buttonStyle(.plain).accessibilityElement(children:.combine).accessibilityAddTraits(on ? .isSelected : [])
                }
                let own = !answers.other[field.id,default:""].trimmingCharacters(in:.whitespacesAndNewlines).isEmpty
                row(number:field.options.count+1,on:own,many:field.kind == .many) {
                    TextField("Otra respuesta",text:Binding { answers.other[field.id,default:""] } set: { text in
                        answers.other[field.id] = text
                        // It takes the place of the option.
                        if field.kind == .one, !text.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty { answers.said[field.id] = .chosen([]) }
                    },axis:.vertical).lineLimit(1...4).font(.subheadline).focused($typing)
                }
                .onTapGesture { typing = true }
            }
            .padding(.horizontal,-6)
        case .range:
            let now:Double = if case .number(let number) = answers.said[field.id] ?? field.start { number } else { field.min }
            VStack(alignment:.leading,spacing:6) {
                Text(Form.amount(now,field.unit)).font(.title2.weight(.semibold)).monospacedDigit().accessibilityHidden(true)
                // Without the system's marks, which are not seen with many steps.
                Slider(value:Binding { now } set: { answers.said[field.id] = .number(Form.snap($0,field.min,field.max,field.step)) },in:field.min...field.max).tint(.ink)
                    .accessibilityLabel(field.asked).accessibilityValue(Form.amount(now,field.unit))
                    .accessibilityAdjustableAction { way in answers.said[field.id] = .number(Form.snap(now+(way == .increment ? field.step : -field.step),field.min,field.max,field.step)) }
                HStack { Text(Form.amount(field.min,field.unit)); Spacer(); Text(Form.amount(field.max,field.unit)) }.font(.caption.monospacedDigit()).foregroundStyle(Color.ink2).accessibilityHidden(true)
            }
        case .text:
            TextField("Escribe aquí",text:Binding { if case .words(let text) = answers.said[field.id] ?? field.start { text } else { "" } } set: { answers.said[field.id] = .words($0) },axis:.vertical).lineLimit(1...6)
                .focused($typing).font(.subheadline).padding(.horizontal,12).padding(.vertical,12).background(.primary.opacity(0.05),in:.rect(cornerRadius:14,style:.continuous))
        }
    }
    /// The number of the option, or its check once chosen, and what it says.
    private func row(number:Int,on:Bool,many:Bool,@ViewBuilder _ content:() -> some View) -> some View {
        let mark = RoundedRectangle(cornerRadius:badge*(many ? 0.27 : 0.5),style:.continuous)
        return HStack(alignment:.top,spacing:11) {
            ZStack {
                if on { Image(systemName:"checkmark").font(.caption2.weight(.bold)).foregroundStyle(Color.paper) }
                else { Text("\(number)").font(.caption.weight(.semibold).monospacedDigit()).foregroundStyle(Color.ink2) }
            }
            .frame(width:badge,height:badge).background(on ? Color.ink : .ink.opacity(0.07),in:mark).padding(.vertical,-badge*0.12).accessibilityHidden(true)
            content()
        }
        .padding(.horizontal,8).padding(.vertical,10).background(Color.ink.opacity(on ? 0.06 : 0),in:.rect(cornerRadius:14,style:.continuous)).contentShape(.rect)
    }

    // MARK: Answered

    /// It takes little: each question with its answer, or only the questions when the conversation went on in other words.
    private func folded(_ heard:[Form.Heard]) -> some View {
        let known = !heard.isEmpty, rows = known ? heard : form.fields.map { Form.Heard(question:$0.asked,answer:"") }
        return Button { ahead = true; answers.page = 0; answers.again = true } label: {
            VStack(alignment:.leading,spacing:8) {
                ForEach(Array(rows.enumerated()),id:\.offset) { _,row in
                    HStack(alignment:.firstTextBaseline,spacing:9) {
                        Image(systemName:known ? "checkmark" : "questionmark.bubble").font(.caption2.weight(.semibold)).foregroundStyle(Color.ink2).frame(width:14).accessibilityHidden(true)
                        FlowLayout(spacing:6) {
                            Text(row.question).foregroundStyle(Color.ink2)
                            if known { Text(row.answer).fontWeight(.medium).foregroundStyle(Color.ink) }
                        }
                    }
                }
            }
            .font(.subheadline).multilineTextAlignment(.leading).frame(maxWidth:.infinity,alignment:.leading).card()
        }
        .buttonStyle(Press()).disabled(sending).accessibilityElement(children:.combine).accessibilityHint("Responder otra vez")
    }
}
