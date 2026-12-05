Original test board made for Dutchman Electronics. Released under CC0 1.0 (public domain): https://creativecommons.org/publicdomain/zero/1.0/

kicad-all-features: the fab outputs of our KiCad board k10-all-features (crates/kicad-pcb/tests/boards/k10-all-features.kicad_pcb, as of commit 2016cc6), for the Gerber reader. Gerber X2 with the Gerber job file, and Excellon drill files. The Gerber reader's overlays for this set should match what the KiCad reader draws for k10-all-features.

Exported with KiCad 10.0.8's kicad-cli on Windows, from a folder holding a copy of k10-all-features.kicad_pcb and k10-all-features.kicad_pro, into a fresh folder `out`:

    kicad-cli pcb export gerbers --output out/ --layers F.Cu,In1.Cu,In2.Cu,B.Cu,F.SilkS,B.SilkS,F.Mask,B.Mask,F.Paste,B.Paste,Edge.Cuts k10-all-features.kicad_pcb
    kicad-cli pcb export drill --output out/ --format excellon --drill-origin absolute --excellon-zeros-format decimal --excellon-oval-format alternate --excellon-units mm --excellon-separate-th k10-all-features.kicad_pcb

The Gerber X3 component layers were added later (issue 316), with the same KiCad 10.0.8 kicad-cli on Windows, from the board unchanged since commit 2016cc6 and its .kicad_pro, in the same way:

    kicad-cli pcb export pos --format gerber --side front --output out/k10-all-features-top-pos.gbr k10-all-features.kicad_pcb
    kicad-cli pcb export pos --format gerber --side back --output out/k10-all-features-bottom-pos.gbr k10-all-features.kicad_pcb

KiCad's Gerber position export writes one side per file and keeps its defaults otherwise (do-not-populate parts included, no board edge). It does not touch the job file, which therefore does not name these two files.

The gerbers command keeps KiCad's defaults otherwise: X2 attributes and the netlist attributes (TO.N, TO.C, TO.P) on, aperture macros on, precision 6 (format 4.6, mm), Protel file extensions, absolute coordinates (no drill/place origin), zones as filled in the file (no refill). It writes the job file k10-all-features-job.gbrjob by itself. The drill command writes plated and non-plated holes in separate files, and one file per blind or buried via span. `--excellon-oval-format alternate` writes a slot as a G85 drilled slot (this board has no slots; see kicad-oval-drills for them).

Coordinates are KiCad's page coordinates in mm with Y up, as the readers give them: the board's corner (100, 100) on KiCad's page (Y down) is (100, -100) here, and the outline runs to (200, -170). Gerber coordinates have 6 decimals; the Excellon files give 3 (0.001 mm).

The files and their X2 file function (TF.FileFunction in the file; the job file's FilesAttributes give the same, spelled `SolderMask` and `SolderPaste`):

| file | KiCad layer | .FileFunction | .FilePolarity |
|---|---|---|---|
| k10-all-features-F_Cu.gtl | F.Cu | Copper,L1,Top | Positive |
| k10-all-features-In1_Cu.g1 | In1.Cu | Copper,L2,Inr | Positive |
| k10-all-features-In2_Cu.g2 | In2.Cu | Copper,L3,Inr | Positive |
| k10-all-features-B_Cu.gbl | B.Cu | Copper,L4,Bot | Positive |
| k10-all-features-F_Silkscreen.gto | F.SilkS | Legend,Top | Positive |
| k10-all-features-B_Silkscreen.gbo | B.SilkS | Legend,Bot | Positive |
| k10-all-features-F_Mask.gts | F.Mask | Soldermask,Top | Negative |
| k10-all-features-B_Mask.gbs | B.Mask | Soldermask,Bot | Negative |
| k10-all-features-F_Paste.gtp | F.Paste | Paste,Top | Positive |
| k10-all-features-B_Paste.gbp | B.Paste | Paste,Bot | Positive |
| k10-all-features-Edge_Cuts.gm1 | Edge.Cuts | Profile,NP | (none) |
| k10-all-features-job.gbrjob | (job file) | | |
| k10-all-features-PTH.drl | plated through holes | Plated,1,4,PTH | |
| k10-all-features-NPTH.drl | non-plated holes | NonPlated,1,4,NPTH | |
| k10-all-features-front-in1.drl | blind via F.Cu to In1.Cu | Plated,1,2,Blind | |
| k10-all-features-in1-in2.drl | buried via In1.Cu to In2.Cu | Plated,2,3,Buried | |
| k10-all-features-top-pos.gbr | top-side parts | Component,L1,Top | Positive |
| k10-all-features-bottom-pos.gbr | bottom-side parts | Component,L4,Bot | Positive |

Things to know about the set:
- The drill files have their file function as a comment, `; #@! TF.FileFunction,...`, and each tool's as `; #@! TA.AperFunction,...` (ViaDrill or ComponentDrill), as the XNC format allows.
- The job file names only the Gerber files, not the drill files.
- The job file gives the stack: 4 copper layers, 1.6 mm, finish ENIG, copper 0.035 (outer) and 0.0175 (inner), FR4 dielectrics 0.2, 1.075 and 0.2, solder mask 0.01 each side. It gives no mask or silkscreen colour.
- The mask files are negative: what is drawn is an opening in the mask.
- The component layers: one ComponentMain flash per part at the footprint's origin with .C (designator), .CFtp (footprint name without the library), .CVal (value), .CLbN (library, `test`), .CMnt and .CRot; no .CHgt. The parts (designator, footprint, value, place in mm with Y up, rotation as KiCad has it, .CRot as written): top J1 Pin PIN (115, -128) 0 / 0, U1 Shapes SHAPES (130, -108) 0 / 0, U4 Stack STACK (155, -164) 0 / 0, U3 Zone ZONE (180, -150) 0 / 0, R1 R_0603 10k (115, -158) 0 / 0, R3 R_0603 4k7 (170, -164) 0 / 0 (do not populate on the board; KiCad lists it); bottom R2 R_0603 1k (135, -158), 90 on the board, written .CRot -90. Each part also has a ComponentOutline,Footprint outline and ComponentPin flashes with .P.
- The copper layers carry KiCad's .P (designator, pin) on every pad flash: SMDPad for U1's pads 1 to 8 and R1, R2 and R3's pads, ComponentPad for the through-hole pads of J1, U1 (pad 9) and U4.

What was changed after the export (with a script, nothing else touched):
- The export time, in every TF.CreationDate (Gerber, Excellon, job file) and in the comment lines (`G04 Created by KiCad (PCBNEW 10.0.8) date ...`, `; DRILL file KiCad 10.0.8 date ...`): set to 2026-11-29 00:00:00, time zone +00:00.
- The project GUID, in every TF.ProjectId and the job file's ProjectId: set to 00000000-0000-0000-0000-000000000000.
- No paths or user names were in the files (KiCad names the files without a folder); TF.SameCoordinates is `Original` (no GUID). The generator (KiCad, Pcbnew, 10.0.8) was kept.
- The component layers were changed the same way (CreationDate, the date comment and the ProjectId GUID), and nothing else.
