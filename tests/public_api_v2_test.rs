//! Public API checks for the Fountain 2.x dependency migration.
//!
//! This integration test compiles the crate as a downstream consumer would,
//! ensuring that its public types are compatible with the Fountain 2.x stack.

use fountain_engine::{CodeParams, CodeScheme, CodeType, Decoder, Encoder, HDPC};
use fountain_raptor_10::raptor_10::{Raptor10SysCode, HDPCType};

fn accepts_fountain_v2_scheme<T: CodeScheme>(_: &T) {}

#[test]
fn public_api_uses_fountain_v2_types() {
    let code = Raptor10SysCode::new_with_default_setting(10);
    accepts_fountain_v2_scheme(&code);

    let _: CodeParams = code.get_params();
    let _: fn(Raptor10SysCode, CodeType) -> Raptor10SysCode = Raptor10SysCode::with_code_type;
    let _: fn(Raptor10SysCode, HDPCType) -> Raptor10SysCode = Raptor10SysCode::with_hdpc_type;

    let _: Encoder = Encoder::new(&code);
    let _: Decoder = Decoder::new(&code);

    let uncached = code.with_hdpc_type(HDPCType::CodeSchemeR10HDPC);
    let (hdpc, _) = uncached.create_precode();
    let _: Box<dyn HDPC> = hdpc.expect("Raptor-10 must provide HDPC");
}
