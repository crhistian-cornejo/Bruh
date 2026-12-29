import SwiftUI

enum Activity:String, CaseIterable {
    case thinking = "Pensando", terminal = "Ejecutando comandos", files = "Revisando archivos"
    case search = "Buscando archivos", editing = "Editando archivos", changing = "Aplicando cambios"
    case creating = "Creando", approval = "Esperando permiso"
    case web = "Buscando en la web", tool = "Usando herramientas", writing = "Escribiendo"
}

extension Activity {
    /// A short caption also identifies the action without colour or motion.
    /// The silhouette is the one the user chose: what he does only changes the colours.
    var pose:(title:String, symbol:String, colors:[Color]) {
        switch self {
        case .thinking: return ("Pensando","ellipsis",Mood.thinking.colors)
        case .search:   return ("Buscando","magnifyingglass",palettes[1])
        case .web:      return ("En la web","globe",palettes[1])
        case .files:    return ("Leyendo","doc.text",Mood.listening.colors)
        case .terminal: return ("Ejecutando","terminal",palettes[3])
        case .editing:  return ("Editando","pencil",palettes[0])
        case .changing: return ("Aplicando","wrench",Mood.delighted.colors)
        case .writing:  return ("Escribiendo","text.alignleft",palettes[1])
        case .creating: return ("Creando","paintbrush",palettes[2])
        case .tool:     return ("Trabajando","gearshape",Mood.calm.colors)
        case .approval: return ("Permiso","hand.raised",Mood.listening.colors)
        }
    }

    /// Fixate briefly while searching; read across a line and return quickly to the left.
    func gaze(at t:Float) -> SIMD2<Float>? {
        switch self {
        case .thinking: return SIMD2(0.34*cos(1.2*t),-0.58)
        case .search,.web: return SIMD2(0.82*tanh(2.8*sin(2.65*t-1)),-0.12+0.21*sin(1.32*t))
        case .files,.writing:
            let line = (t / (self == .files ? 1.6 : 2.1)).truncatingRemainder(dividingBy:1)
            let x = min(line/0.82,(1-line)/0.18)
            return SIMD2((x-0.5)*1.25,0.32+0.1*x)
        case .editing,.terminal,.changing: return SIMD2(0.24*sin(3.8*t),0.38+0.09*cos(7.6*t))
        case .approval: return .zero
        case .creating,.tool: return nil
        }
    }
}
