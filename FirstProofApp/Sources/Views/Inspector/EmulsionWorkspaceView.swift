import SwiftUI
import FirstProofBridge

public struct EmulsionWorkspaceView: View {
    @Environment(AppViewModel.self) private var viewModel
    
    public init() {}
    
    private var emulsionEntries: [EmulsionCatalogEntry] {
        getEmulsionCatalog()
    }
    
    private var printMediaEntries: [PrintMediaCatalogEntry] {
        getPrintMediaCatalog()
    }
    
    private var hasActiveEmulsionEdits: Bool {
        FirstProofBridge.hasActiveEmulsionEdits(edits: viewModel.currentEdits)
    }
    
    private var isMonochromeActive: Bool {
        FirstProofBridge.isMonochromeActive(
            emulsion: viewModel.emulsionArchetype,
            printMedia: viewModel.printMedia
        )
    }
    
    private var hasActivePrintEdits: Bool {
        FirstProofBridge.hasActivePrintEdits(edits: viewModel.currentEdits)
    }
    
    public var body: some View {
        @Bindable var viewModel = viewModel
        VStack(alignment: .leading, spacing: 14) {
            // MARK: - Section 1: Upstream Recording Emulsion
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Text("RECORDING EMULSION")
                        .font(.caption)
                        .fontWeight(.bold)
                        .foregroundColor(.secondary)
                    Spacer()
                    Button(action: {
                        viewModel.resetEmulsion()
                    }) {
                        Image(systemName: "arrow.counterclockwise")
                            .font(.system(size: 11, weight: .semibold))
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                    .disabled(!hasActiveEmulsionEdits)
                    .help("Reset Recording Emulsion to Linear Sensor Raw")
                }
                
                // Emulsion Stock Picker
                VStack(alignment: .leading, spacing: 6) {
                    Text("Film Stock Archetype")
                        .font(.caption)
                        .foregroundColor(.secondary)
                    
                    Picker("", selection: Binding<EmulsionArchetype>(
                        get: { viewModel.emulsionArchetype },
                        set: { viewModel.setEmulsionArchetype($0) }
                    )) {
                        ForEach(emulsionEntries.filter { $0.group == .none }, id: \.archetype) { entry in
                            Text(entry.pickerLabel).tag(entry.archetype)
                        }
                        
                        Divider()
                        
                        Section("Color Negative (C-41 & Cinema)") {
                            ForEach(emulsionEntries.filter { $0.group == .colorNegative }, id: \.archetype) { entry in
                                Text(entry.pickerLabel).tag(entry.archetype)
                            }
                        }
                        
                        Section("Color Reversal / Slide (E-6 & K-14)") {
                            ForEach(emulsionEntries.filter { $0.group == .colorReversal }, id: \.archetype) { entry in
                                Text(entry.pickerLabel).tag(entry.archetype)
                            }
                        }
                        
                        Section("Monochrome Silver & Diffusion") {
                            ForEach(emulsionEntries.filter { $0.group == .monochromeAndDiffusion }, id: \.archetype) { entry in
                                Text(entry.pickerLabel).tag(entry.archetype)
                            }
                        }
                    }
                    .labelsHidden()
                    .pickerStyle(.menu)
                }
                
                // Emulsion Info & Controls when active
                if viewModel.emulsionArchetype != .none {
                    HStack(alignment: .top, spacing: 8) {
                        Image(systemName: "film")
                            .font(.system(size: 11))
                            .foregroundColor(.accentColor)
                            .padding(.top, 1)
                        Text(emulsionDescriptionText(archetype: viewModel.emulsionArchetype))
                            .font(.caption2)
                            .foregroundColor(.secondary)
                            .lineLimit(nil)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .padding(8)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Color(NSColor.controlBackgroundColor).opacity(0.6))
                    .cornerRadius(6)
                    
                    // Film Format / Instant Print Format
                    VStack(alignment: .leading, spacing: 4) {
                        Text(viewModel.emulsionArchetype == .cambridgeDiffusion100 ? "Instant Print Format" : "Film Format Gate")
                            .font(.system(size: 10, weight: .medium))
                            .foregroundColor(.secondary)
                        
                        Picker("", selection: Binding<EmulsionFormat>(
                            get: { viewModel.emulsionFormat },
                            set: { viewModel.setEmulsionFormat($0) }
                        )) {
                            ForEach(getEmulsionFormatsForArchetype(archetype: viewModel.emulsionArchetype), id: \.format) { entry in
                                Text(entry.label).tag(entry.format)
                            }
                        }
                        .labelsHidden()
                        .pickerStyle(.menu)
                    }
                    
                    // Carbon Rem-Jet Anti-Halation Layer (Rochester Cinema 500)
                    if viewModel.emulsionArchetype == .rochesterCinema500 {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("Carbon Rem-Jet Backing")
                                .font(.system(size: 10, weight: .medium))
                                .foregroundColor(.secondary)
                            
                            Picker("", selection: Binding<RemjetBackingMode>(
                                get: { viewModel.remjetBacking },
                                set: { viewModel.setRemjetBacking($0) }
                            )) {
                                ForEach(getRemjetBackingCatalog(), id: \.mode) { entry in
                                    Text(entry.label).tag(entry.mode)
                                }
                            }
                            .labelsHidden()
                            .pickerStyle(.menu)
                        }
                    }
                    
                    // Push / Pull Development EV
                    VStack(alignment: .leading, spacing: 2) {
                        SliderRow(
                            slider: .emulsionExposure,
                            value: $viewModel.emulsionExposure,
                            onReset: { viewModel.resetSlider(.emulsionExposure) },
                            onEditingChanged: { viewModel.handleSliderEditing($0, slider: .emulsionExposure) },
                            onCancel: { viewModel.cancelSliderScrub() },
                            customLabel: "Push / Pull EV"
                        )
                        HStack {
                            Text("-2.0 EV (Pull)")
                            Spacer()
                            Text("0.0 (Normal)")
                            Spacer()
                            Text("+2.0 EV (Push)")
                        }
                        .font(.system(size: 9))
                        .foregroundColor(.secondary.opacity(0.7))
                    }
                }
                
                // Physical Optical Grain Resynthesis (Adaptive Emulsion Engine)
                Toggle("Optical Emulsion Grain", isOn: Binding<Bool>(
                    get: { viewModel.emulsionGrainMode != .off },
                    set: { viewModel.setEmulsionGrainEnabled($0) }
                ))
                .toggleStyle(.switch)
                
                if viewModel.emulsionGrainMode != .off {
                    SliderRow(
                        slider: .grainSize,
                        value: $viewModel.grainSize,
                        onReset: { viewModel.resetSlider(.grainSize) },
                        onEditingChanged: { viewModel.handleSliderEditing($0, slider: .grainSize) },
                        onCancel: { viewModel.cancelSliderScrub() },
                        customLabel: "Grain Size"
                    )
                    SliderRow(
                        slider: .grainAmount,
                        value: $viewModel.grainAmount,
                        onReset: { viewModel.resetSlider(.grainAmount) },
                        onEditingChanged: { viewModel.handleSliderEditing($0, slider: .grainAmount) },
                        onCancel: { viewModel.cancelSliderScrub() },
                        customLabel: "Grain Amount"
                    )
                }
            }
            
            Divider()
                .padding(.vertical, 2)
            
            // MARK: - Section 2: Darkroom Print Media
            VStack(alignment: .leading, spacing: 10) {
                HStack {
                    Text("DARKROOM PRINT MEDIA")
                        .font(.caption)
                        .fontWeight(.bold)
                        .foregroundColor(.secondary)
                    Spacer()
                    Button(action: {
                        viewModel.resetPrintMedia()
                    }) {
                        Image(systemName: "arrow.counterclockwise")
                            .font(.system(size: 11, weight: .semibold))
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                    .disabled(!hasActivePrintEdits)
                    .help("Reset Darkroom Print Media to Digital Passthrough")
                }
                
                // Print Media Archetype Selector
                VStack(alignment: .leading, spacing: 6) {
                    Text("Print Medium Archetype")
                        .font(.caption)
                        .foregroundColor(.secondary)
                    
                    Picker("", selection: Binding<PrintMediaMode>(
                        get: { viewModel.printMedia },
                        set: { viewModel.setPrintMedia($0) }
                    )) {
                        ForEach(printMediaEntries.filter { $0.group == .none }, id: \.media) { entry in
                            Text(entry.pickerLabel).tag(entry.media)
                        }
                        
                        Divider()
                        
                        Section("Color Print Media") {
                            ForEach(printMediaEntries.filter { $0.group == .colorPrint }, id: \.media) { entry in
                                Text(entry.pickerLabel).tag(entry.media)
                            }
                        }
                        
                        Section("Monochrome Media & Archival Chemistry") {
                            ForEach(printMediaEntries.filter { $0.group == .monochromeArchival }, id: \.media) { entry in
                                Text(entry.pickerLabel).tag(entry.media)
                            }
                        }
                    }
                    .labelsHidden()
                    .pickerStyle(.menu)
                }
                
                // Process Summary Description
                if viewModel.printMedia != .none {
                    HStack(spacing: 8) {
                        Image(systemName: isMonochromeActive ? "moon.stars.fill" : "paintpalette.fill")
                            .font(.system(size: 11))
                            .foregroundColor(.accentColor)
                        Text(printMediaDescriptionText(media: viewModel.printMedia))
                            .font(.caption2)
                            .foregroundColor(.secondary)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .padding(8)
                    .background(Color(NSColor.controlBackgroundColor).opacity(0.6))
                    .cornerRadius(6)
                }
                
                // Optical Enlarger Spectral Filtration (B&W Conversion)
                if isMonochromeActive {
                    Divider()
                        .padding(.vertical, 2)
                    
                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            Text("ENLARGER SPECTRAL FILTRATION")
                                .font(.system(size: 10, weight: .bold))
                                .foregroundColor(.secondary)
                            Spacer()
                        }
                        
                        Picker("", selection: Binding<EnlargerFilterMode>(
                            get: { viewModel.enlargerFilter },
                            set: { viewModel.setEnlargerFilter($0) }
                        )) {
                            ForEach(getEnlargerFilterCatalog(), id: \.filter) { entry in
                                Text(entry.label).tag(entry.filter)
                            }
                        }
                        .labelsHidden()
                        .pickerStyle(.menu)
                        
                        Text("Physical optical glass filtration placed in the enlarger light path.")
                            .font(.system(size: 10))
                            .foregroundColor(.secondary.opacity(0.8))
                    }
                }
                
                // The Rule of Three Darkroom Controls
                if viewModel.printMedia != .none {
                    Divider()
                        .padding(.vertical, 2)
                    
                    Text("DARKROOM ADJUSTMENTS")
                        .font(.system(size: 10, weight: .bold))
                        .foregroundColor(.secondary)
                    
                    // 1. Paper Grade / Hardness
                    VStack(alignment: .leading, spacing: 2) {
                        SliderRow(
                            slider: .printPaperGrade,
                            value: $viewModel.printPaperGrade,
                            onReset: { viewModel.resetSlider(.printPaperGrade) },
                            onEditingChanged: { viewModel.handleSliderEditing($0, slider: .printPaperGrade) },
                            onCancel: { viewModel.cancelSliderScrub() }
                        )
                        HStack {
                            Text("Grade 0 (Soft)")
                            Spacer()
                            Text("Grade 2 (Norm)")
                            Spacer()
                            Text("Grade 4 (Hard)")
                        }
                        .font(.system(size: 9))
                        .foregroundColor(.secondary.opacity(0.7))
                    }
                    
                    // 2. Process Depth
                    VStack(alignment: .leading, spacing: 2) {
                        SliderRow(
                            slider: .printProcessDepth,
                            value: $viewModel.printProcessDepth,
                            onReset: { viewModel.resetSlider(.printProcessDepth) },
                            onEditingChanged: { viewModel.handleSliderEditing($0, slider: .printProcessDepth) },
                            onCancel: { viewModel.cancelSliderScrub() }
                        )
                        HStack {
                            Text(isMonochromeActive ? "Untuned Silver" : "Base Dye")
                            Spacer()
                            Text(isMonochromeActive ? "Archival Toner" : "Full Coupling")
                        }
                        .font(.system(size: 9))
                        .foregroundColor(.secondary.opacity(0.7))
                    }
                } else {
                    // Passthrough state callout
                    VStack(alignment: .leading, spacing: 8) {
                        Text("Pure Digital Capture Passthrough")
                            .font(.caption)
                            .fontWeight(.medium)
                            .foregroundColor(.primary)
                        Text("Select an authentic photographic print medium above to emulate chemical darkroom paper sensitometry, optical enlarger filtration, and archival chemical toners.")
                            .font(.caption2)
                            .foregroundColor(.secondary)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .padding(12)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Color(NSColor.controlBackgroundColor).opacity(0.4))
                    .cornerRadius(8)
                }
            }
        }
        .padding(.top, 4)
    }
}
