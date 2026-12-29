import Foundation

/// When the welcome shows, on a shelf of its own so that nothing of the Mac is read or left behind.
@MainActor func welcome() {
    let name = "pe.corx.Bruh.check.greeting"
    let shelf = UserDefaults(suiteName:name)!
    defer { shelf.removePersistentDomain(forName:name) }
    func fresh() { shelf.removePersistentDomain(forName:name) }

    fresh()
    check("la bienvenida sale la primera vez",Greeting.due(paired:false,in:shelf))
    check("y vuelve a salir si se cerró la app antes de acabarla",Greeting.due(paired:false,in:shelf))
    Greeting.seen(in:shelf)
    check("vista, no vuelve",!Greeting.due(paired:false,in:shelf))
    fresh()
    check("quien ya estaba emparejado no la ve al actualizar",!Greeting.due(paired:true,in:shelf))
    check("ni al desconectar después",!Greeting.due(paired:false,in:shelf))
}
