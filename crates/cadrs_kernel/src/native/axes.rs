// Parts of this file are derived from Open CASCADE Technology (OCCT,
// https://github.com/Open-Cascade-SAS/OCCT): translated from its C++, added 2026-10-17. The
// derived parts, and the OCCT files (paths in src/ of V7_8_0) they come from:
//
// - `ax2_x`: gp/gp_Ax2.cxx
//
// Copyright (c) 1995-1999 Matra Datavision
// Copyright (c) 1999-2014 OPEN CASCADE SAS
//
// Those parts are licensed under LGPL-2.1-only WITH OCCT-exception-1.0 (LICENSE-LGPL-2.1 and
// LICENSE-OCCT-EXCEPTION in the root of this repository), not under MIT or Apache-2.0. See
// crates/cadrs_kernel/NOTICE. The notice of the OCCT files:
//
// This library is free software; you can redistribute it and/or modify it under
// the terms of the GNU Lesser General Public License version 2.1 as published
// by the Free Software Foundation, with special exception defined in the file
// OCCT_LGPL_EXCEPTION.txt. Consult the file LICENSE_LGPL_21.txt included in OCCT
// distribution for complete text of the license and disclaimer of any warranty.
//
// Alternatively, this file may be used under the terms of Open CASCADE
// commercial license or contractual agreement.

//! OCCT's placement conventions the kernel's DRAW-compatible builders share.

use super::math::*;

/// OCCT's x direction for a placement with only its main direction (`gp_Ax2(P, V)`).
pub fn ax2_x(v: &V3) -> V3 {
    let (a, b, c) = (v.x, v.y, v.z);
    let (aa, ba, ca) = (a.abs(), b.abs(), c.abs());
    let d = if ba <= aa && ba <= ca {
        if aa > ca {
            V3::new(-c, 0.0, a)
        } else {
            V3::new(c, 0.0, -a)
        }
    } else if aa <= ba && aa <= ca {
        if ba > ca {
            V3::new(0.0, -c, b)
        } else {
            V3::new(0.0, c, -b)
        }
    } else if aa > ba {
        V3::new(-b, a, 0.0)
    } else {
        V3::new(b, -a, 0.0)
    };
    d.normalize()
}
