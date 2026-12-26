import SwiftUI
import AppKit
import FirstProofBridge

/// Flat matte darkroom slider operating strictly on normalized `[0.0, 1.0]` track space.
/// Matches the quiet neutral slate styling of `firstproof-linux/ui/style.css` (`#323232` trough,
/// `#8c8c8c` fill, flat `12x12` `#dcdcdc` thumb with `1px` `#181818` border, zero drop shadows).
public struct TactileSlider: View {
    @Binding public var value: Float
    public let range: ClosedRange<Float>
    public var bipolarZeroNorm: Float? = nil
    public var onReset: (() -> Void)? = nil
    public var onEditingChanged: ((Bool) -> Void)? = nil
    public var onCancel: (() -> Void)? = nil

    @State private var isDragging: Bool = false
    @State private var dragStartValue: Float = 0
    @State private var dragStartLocationX: CGFloat = 0
    @State private var keyMonitor: Any? = nil
    @State private var lastClickTime: Date? = nil

    private static let troughColor = Color(red: 50.0 / 255.0, green: 50.0 / 255.0, blue: 50.0 / 255.0)
    private static let fillColor = Color(red: 140.0 / 255.0, green: 140.0 / 255.0, blue: 140.0 / 255.0)
    private static let thumbColor = Color(red: 220.0 / 255.0, green: 220.0 / 255.0, blue: 220.0 / 255.0)
    private static let thumbBorderColor = Color(red: 24.0 / 255.0, green: 24.0 / 255.0, blue: 24.0 / 255.0)

    public init(
        value: Binding<Float>,
        range: ClosedRange<Float> = 0.0...1.0,
        bipolarZeroNorm: Float? = nil,
        onReset: (() -> Void)? = nil,
        onEditingChanged: ((Bool) -> Void)? = nil,
        onCancel: (() -> Void)? = nil
    ) {
        self._value = value
        self.range = range
        self.bipolarZeroNorm = bipolarZeroNorm
        self.onReset = onReset
        self.onEditingChanged = onEditingChanged
        self.onCancel = onCancel
    }

    private func normalizedPosition(for val: Float) -> CGFloat {
        let span = range.upperBound - range.lowerBound
        guard span > 0 else { return 0.5 }
        let clamped = min(max(val, range.lowerBound), range.upperBound)
        return CGFloat((clamped - range.lowerBound) / span)
    }

    private func valueForNormalized(_ norm: CGFloat) -> Float {
        let span = range.upperBound - range.lowerBound
        let clamped = min(max(norm, 0.0), 1.0)
        return min(max(range.lowerBound + Float(clamped) * span, range.lowerBound), range.upperBound)
    }

    private func teardownMonitor() {
        if let monitor = keyMonitor {
            NSEvent.removeMonitor(monitor)
            keyMonitor = nil
        }
    }

    private var effectiveZeroNorm: CGFloat? {
        if let explicit = bipolarZeroNorm {
            return CGFloat(min(max(explicit, 0.0), 1.0))
        }
        if range.lowerBound < 0 && range.upperBound > 0 {
            return normalizedPosition(for: 0.0)
        }
        return nil
    }

    public var body: some View {
        GeometryReader { geo in
            let totalWidth = geo.size.width
            let thumbDiameter: CGFloat = 12
            let trackHeight: CGFloat = 3
            let usableTrackWidth = max(totalWidth - thumbDiameter, 1)
            let norm = normalizedPosition(for: value)
            let thumbCenterX = thumbDiameter / 2 + norm * usableTrackWidth
            let zeroNorm = effectiveZeroNorm

            ZStack(alignment: .leading) {
                // 1. Flat matte trough (#323232, zero border/shadow)
                Rectangle()
                    .fill(Self.troughColor)
                    .frame(height: trackHeight)
                    .padding(.horizontal, thumbDiameter / 2)

                // 2. Flat active fill (#8c8c8c)
                if let zNorm = zeroNorm {
                    let zeroCenterX = thumbDiameter / 2 + zNorm * usableTrackWidth
                    let fillLeft = min(zeroCenterX, thumbCenterX)
                    let fillWidth = abs(thumbCenterX - zeroCenterX)
                    Rectangle()
                        .fill(Self.fillColor)
                        .frame(width: fillWidth, height: trackHeight)
                        .offset(x: fillLeft)

                    // 3. Subtle center detent tick for bipolar adjustments
                    Rectangle()
                        .fill(Color.white.opacity(0.35))
                        .frame(width: 1, height: 7)
                        .offset(x: zeroCenterX - 0.5)
                } else if norm > 0.001 {
                    let fillWidth = norm * usableTrackWidth
                    Rectangle()
                        .fill(Self.fillColor)
                        .frame(width: fillWidth, height: trackHeight)
                        .offset(x: thumbDiameter / 2)
                }

                // 4. Flat matte thumb (12x12, #dcdcdc, 1px #181818 border, zero bevel/shadow)
                Circle()
                    .fill(Self.thumbColor)
                    .frame(width: thumbDiameter, height: thumbDiameter)
                    .overlay(
                        Circle()
                            .stroke(Self.thumbBorderColor, lineWidth: 1)
                    )
                    .offset(x: thumbCenterX - thumbDiameter / 2)
            }
            .frame(height: 18)
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { gesture in
                        if !isDragging {
                            let now = Date()
                            if let last = lastClickTime, now.timeIntervalSince(last) < NSEvent.doubleClickInterval {
                                lastClickTime = nil
                                onReset?()
                                return
                            }
                            lastClickTime = now

                            isDragging = true
                            dragStartValue = value
                            dragStartLocationX = gesture.startLocation.x
                            onEditingChanged?(true)

                            teardownMonitor()
                            keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
                                if event.keyCode == 53 { // Escape: Rollback pending drag scrub
                                    value = dragStartValue
                                    isDragging = false
                                    teardownMonitor()
                                    onCancel?()
                                    return nil
                                }
                                return event
                            }
                        }

                        let isShift = NSEvent.modifierFlags.contains(.shift)
                        if isShift {
                            let deltaX = gesture.location.x - dragStartLocationX
                            let fineRatio: CGFloat = 0.10
                            let deltaNorm = (deltaX * fineRatio) / usableTrackWidth
                            let baseNorm = normalizedPosition(for: dragStartValue)
                            let newNorm = min(max(baseNorm + deltaNorm, 0.0), 1.0)
                            value = self.valueForNormalized(newNorm)
                        } else {
                            let clickLocationX = gesture.location.x
                            let newNorm = min(max((clickLocationX - thumbDiameter / 2) / usableTrackWidth, 0.0), 1.0)
                            value = self.valueForNormalized(newNorm)
                        }
                    }
                    .onEnded { gesture in
                        teardownMonitor()
                        isDragging = false
                        if abs(gesture.translation.width) > 2 {
                            lastClickTime = nil
                        }
                        onEditingChanged?(false)
                    }
            )
            .onDisappear {
                teardownMonitor()
            }
        }
        .frame(height: 18)
    }
}

public struct SliderRow: View {
    public let slider: AdjustmentId
    public let label: String
    @Binding public var value: Float
    public let spec: SliderSpec
    public let onReset: () -> Void
    public var onEditingChanged: ((Bool) -> Void)? = nil
    public var onCancel: (() -> Void)? = nil

    /// Canonical schema-driven initializer backed by `firstproof-engine/src/schema.rs`.
    /// Tracks operate strictly in normalized `[0.0, 1.0]` space so non-linear curves (such as
    /// mired Kelvin temperature) work without frontend-specific slider subclasses.
    public init(
        slider: AdjustmentId,
        value: Binding<Float>,
        onReset: @escaping () -> Void,
        onEditingChanged: ((Bool) -> Void)? = nil,
        onCancel: (() -> Void)? = nil,
        customLabel: String? = nil
    ) {
        let resolvedSpec = getSliderSpec(id: slider)
        self.slider = slider
        self.spec = resolvedSpec
        self.label = customLabel ?? resolvedSpec.name
        self._value = value
        self.onReset = onReset
        self.onEditingChanged = onEditingChanged
        self.onCancel = onCancel
    }

    private var normalizedBinding: Binding<Float> {
        Binding<Float>(
            get: {
                Float(sliderValueToNorm(id: slider, value: Double(value)))
            },
            set: { newNorm in
                value = Float(sliderNormToValue(id: slider, norm: Double(newNorm)))
            }
        )
    }

    private var zeroNorm: Float? {
        guard spec.isBipolar else { return nil }
        return Float(sliderValueToNorm(id: slider, value: 0.0))
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            HStack {
                Text(label)
                    .font(.subheadline)
                    .onTapGesture(count: 2, perform: onReset)
                Spacer()
                Text(sliderFormatValue(id: slider, value: Double(value)))
                    .font(.caption)
                    .monospacedDigit()
                    .foregroundColor(.secondary)
            }

            TactileSlider(
                value: normalizedBinding,
                range: 0.0...1.0,
                bipolarZeroNorm: zeroNorm,
                onReset: onReset,
                onEditingChanged: onEditingChanged,
                onCancel: onCancel
            )
        }
    }
}

public struct MetadataRow: View {
    public let label: String
    public let value: String

    public init(label: String, value: String) {
        self.label = label
        self.value = value
    }

    public var body: some View {
        HStack {
            Text(label)
                .font(.caption)
                .foregroundColor(.secondary)
            Spacer()
            Text(value)
                .font(.caption)
                .fontWeight(.medium)
                .lineLimit(1)
        }
    }
}
