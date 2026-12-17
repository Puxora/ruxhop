import SwiftUI

struct StartupScreen: View {
    let error: String?
    let retry: () -> Void
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        GeometryReader { geometry in
            ScrollView {
                VStack(spacing: 22) {
                    brand
                    VStack(spacing: 10) {
                        Text("RuxHop")
                            .font(.title2.weight(.semibold))
                        if let error {
                            Text(error)
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                            Button(t("retry"), action: retry)
                                .buttonStyle(.borderedProminent)
                                .controlSize(.large)
                                .padding(.top, 6)
                        } else {
                            Text(t("loading"))
                                .font(.subheadline.weight(.medium))
                                .foregroundStyle(.secondary)
                        }
                    }
                    .multilineTextAlignment(.center)
                }
                .padding(.horizontal, 26)
                .padding(.vertical, 30)
                .frame(maxWidth: 360)
                .frame(maxWidth: .infinity, minHeight: geometry.size.height)
            }
            .scrollIndicators(.hidden)
        }
        .background {
            ZStack {
                Color(.systemGroupedBackground)
                RadialGradient(
                    colors: [Color.accentColor.opacity(colorScheme == .dark ? 0.20 : 0.12), .clear],
                    center: UnitPoint(x: 0.5, y: 0.43),
                    startRadius: 12,
                    endRadius: 290
                )
            }
            .ignoresSafeArea()
        }
    }

    private var brand: some View {
        ZStack {
            Circle()
                .strokeBorder(Color.accentColor.opacity(0.12), lineWidth: 1)
                .frame(width: 128, height: 128)
            Circle()
                .strokeBorder(Color.accentColor.opacity(0.20), lineWidth: 1)
                .frame(width: 108, height: 108)
            if error == nil {
                TimelineView(.animation(minimumInterval: 1.0 / 30.0, paused: reduceMotion)) { timeline in
                    let elapsed = timeline.date.timeIntervalSinceReferenceDate
                    let turn = elapsed.truncatingRemainder(dividingBy: 1.65) / 1.65
                    Circle()
                        .trim(from: 0, to: 0.26)
                        .stroke(
                            AngularGradient(
                                colors: [Color.accentColor.opacity(0.08), .accentColor],
                                center: .center,
                                startAngle: .degrees(0),
                                endAngle: .degrees(94)
                            ),
                            style: StrokeStyle(lineWidth: 2.5, lineCap: .round)
                        )
                        .frame(width: 108, height: 108)
                        .rotationEffect(.degrees(reduceMotion ? -90 : turn * 360 - 90))
                        .shadow(color: Color.accentColor.opacity(0.35), radius: 6)
                }
            }
            Image("BrandMark")
                .resizable()
                .scaledToFit()
                .frame(width: 64, height: 64)
                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
                .shadow(color: Color.accentColor.opacity(0.25), radius: 12, y: 4)
        }
        .frame(width: 132, height: 132)
        .accessibilityHidden(true)
    }
}
