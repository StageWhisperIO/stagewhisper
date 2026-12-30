import SwiftUI

@available(macOS 14, *)
@Observable
final class BarLook {
    var scale: CGFloat = 1
}

@available(macOS 14, *)
let barLook = BarLook()

@available(macOS 14, *)
func scaled(_ length: CGFloat) -> CGFloat {
    length * barLook.scale
}

@available(macOS 14, *)
struct BarBackground: View {
    private let shape = RoundedRectangle(cornerRadius: 22, style: .continuous)

    var body: some View {
        shape
            .fill(Color(red: 11 / 255, green: 14 / 255, blue: 22 / 255))
            .overlay(shape.strokeBorder(.white.opacity(0.1), lineWidth: 1))
            .allowsHitTesting(false)
    }
}

@_cdecl("sw_glass_set_scale")
func setBarScale(_ scale: Double) {
    DispatchQueue.main.async {
        guard #available(macOS 14, *) else { return }
        barLook.scale = scale
    }
}
