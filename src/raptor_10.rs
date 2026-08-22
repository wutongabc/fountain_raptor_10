use crate::cached_R10HDPC::CachedR10HDPC;
use crate::generator::math_util::*;
use crate::generator::rfc5053_degree_set::RFC5053DegreeSet;
/// *Raptor10 Systematic Code (RFC 5053)*
///
/// This module implements systematic fountain codes using Raptor10 (RFC 5053)
/// parameters and degree set generator.
///
/// # Overview
///
/// Raptor10 is a rateless erasure code specified in RFC 5053, which is simpler
/// than RaptorQ (RFC 6330) but still provides excellent performance for many applications.
///
/// # Features
///
/// - Uses RFC 5053 degree set generator
/// - Uses HDPC10 precode from fountain_basic
/// - Uses default LDPC precode
/// - Supports systematic encoding
use fountain_engine::traits::{CodeScheme, HDPC, LDPC};
use fountain_engine::types::{CodeParams, CodeType, DecodingConfig, SubstitutionMethod};
use fountain_scheme::precodes::hdpc_binary::R10HDPC;
use fountain_scheme::precodes::ldpc::R10LDPC;
use std::sync::{Arc, OnceLock};

/// Selects the Raptor-10 HDPC implementation.
#[derive(Clone, Debug)]
pub enum HDPCType {
    R10HDPC,
    CodeSchemeR10HDPC,
}

impl HDPCType {
    fn create(
        &self,
        _params: &CodeParams,
        cache: Arc<OnceLock<(CodeParams, Vec<usize>, Vec<Vec<u8>>)>>,
    ) -> Box<dyn HDPC> {
        match self {
            HDPCType::R10HDPC => Box::new(CachedR10HDPC::new(cache)),
            HDPCType::CodeSchemeR10HDPC => Box::new(R10HDPC::new()),
        }
    }
}

/// Raptor10 Systematic Code (RFC 5053)
///
/// This struct provides a systematic fountain code implementation using Raptor10
/// parameters as specified in RFC 5053.
///
/// # Components
///
/// - **Degree Set**: RFC 5053 LT encoding symbol generator
/// - **HDPC**: HDPC10 from fountain_basic
/// - **LDPC**: Configurable LDPC type (default: ReversedLDPC)
///
/// # Parameters
///
/// Raptor10 calculates intermediate parameters L, S, H from the number of source symbols K:
/// - K: Number of source symbols
/// - L = K + S + H: Number of intermediate symbols
/// - S: LDPC symbols (smallest prime >= ceil(0.01*K) + X)
/// - H: HDPC symbols (smallest H where C(H, ceil(H/2)) >= K + S)
#[derive(Clone)]
pub struct Raptor10SysCode {
    params: CodeParams,
    //ldpc_creator: Box<dyn Fn(&CodeParams) -> Box<dyn LDPC>>,
    k: usize, // Store k for RFC5053DegreeSet creation
    code_type: CodeType,
    hdpc_type: HDPCType,
    cached_hdpc_lu: Arc<OnceLock<(CodeParams, Vec<usize>, Vec<Vec<u8>>)>>, // Cache for LU decomposition
}

impl Raptor10SysCode {
    /// Create a new Raptor10 Systematic Code
    ///
    /// # Arguments
    ///
    /// * `k` - Number of source symbols
    /// * `_dmax` - Maximum degree for LT encoding (not used but kept for API compatibility)
    /// * `ldpc_type` - LDPC type
    ///
    /// # Returns
    ///
    /// A new `Raptor10SysCode` instance
    ///
    /// # Algorithm
    ///
    /// Calculates RFC 5053 parameters:
    /// 1. Calculate X: smallest integer where X*(X-1) >= 2*K
    /// 2. Calculate S: smallest prime >= ceil(0.01*K) + X
    /// 3. Calculate H: smallest H where C(H, ceil(H/2)) >= K + S
    /// 4. L = K + S + H (total intermediate symbols)
    pub fn new(k: usize, _dmax: usize) -> Self {
        // Calculate RFC 5053 parameters
        let k_u32 = k as u32;

        // Calculate X: smallest X where X*(X-1) >= 2*K
        let x_val = calculate_x_val(k_u32);

        // Calculate S: smallest prime >= ceil(0.01*K) + X
        let s = calculate_s(k_u32, x_val);

        // Calculate H: smallest H where C(H, ceil(H/2)) >= K + S
        let h = calculate_h(k_u32, s);

        // L = K + S + H (intermediate symbols)
        let _l = k_u32 + s + h; // Used for documentation purposes

        // For Raptor10, all K source symbols are active (no inactive symbols in the precode matrix)
        // So a = k
        let params = CodeParams::new(
            k,          // k: number of source symbols
            k,          // a: all source symbols are active
            s as usize, // l: LDPC symbols (S)
            h as usize, // h: HDPC symbols (H)
        );

        Self {
            params,
            k,
            code_type: CodeType::Systematic,
            hdpc_type: HDPCType::R10HDPC,
            cached_hdpc_lu: Arc::new(OnceLock::new()), // Initialize the cache for LU decomposition
        }
    }

    /// Create a new Raptor10 Systematic Code with default settings
    ///
    /// Uses HDPC10 and ReversedLDPC types
    ///
    /// # Arguments
    ///
    /// * `k` - Number of source symbols
    ///
    /// # Returns
    ///
    /// A new `Raptor10SysCode` instance with default settings
    pub fn new_with_default_setting(k: usize) -> Self {
        Self::new(k, 30.min(k))
    }

    fn dynamic_inactivation_budget(&self) -> usize {
        self.params.num_pre_inactive() + self.k / 2 + 10
    }

    pub fn with_code_type(mut self, code_type: CodeType) -> Self {
        self.code_type = code_type;
        self
    }

    /// Overrides the HDPC implementation. The default is the cached implementation.
    pub fn with_hdpc_type(mut self, hdpc_type: HDPCType) -> Self {
        self.hdpc_type = hdpc_type;
        self
    }
}

impl CodeScheme for Raptor10SysCode {
    /// Get the code parameters
    fn get_params(&self) -> CodeParams {
        self.params.clone()
    }

    /// Get the code type (Systematic)
    fn code_type(&self) -> CodeType {
        self.code_type
    }

    /// Create a degree set function using RFC 5053 degree set generator
    ///
    /// This uses the RFC 5053 LT Encoding Symbol Generator (LTEnc[])
    /// which deterministically generates indices for intermediate symbols
    /// to be XORed together for each encoding symbol.
    fn create_degree_set_fn(&self) -> Box<dyn FnMut(usize) -> Vec<usize>> {
        // Use RFC 5053 degree set
        // let mut degree_set = RFC5053DegreeSet::new(self.k);
        let mut degree_set =
            RFC5053DegreeSet::new_with_params(self.k, self.params.l, self.params.h);
        let threshold = self.params.num_active();
        Box::new(move |coded_id| {
            let (mut active_indices, inactive_indices) = degree_set.degree_set(coded_id);
            active_indices.extend(inactive_indices.iter().map(|&i| i + threshold));
            active_indices
        })
    }

    /// Create precode instances (both HDPC and LDPC)
    ///
    /// Uses HDPC10 from fountain_basic and configurable LDPC type
    fn create_precode(&self) -> (Option<Box<dyn HDPC>>, Option<Box<dyn LDPC>>) {
        let hdpc = Some(
            self.hdpc_type
                .create(&self.params, self.cached_hdpc_lu.clone()),
        );

        let ldpc: Option<Box<dyn LDPC>> = Some(Box::new(R10LDPC::new(&self.params)));

        (hdpc, ldpc)
    }

    fn decoding_config(&self) -> DecodingConfig {
        let mut config = DecodingConfig::default();
        if self.params.k > 500 {
            config.subs_method = SubstitutionMethod::Original;
        }
        config.with_max_inact_num(self.dynamic_inactivation_budget())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hdpc_lu(code: &Raptor10SysCode) -> (Vec<usize>, Vec<Vec<u8>>) {
        let params = code.get_params();
        let (hdpc, ldpc) = code.create_precode();
        let hdpc = hdpc.expect("Raptor-10 must provide HDPC");
        let ldpc = ldpc.expect("Raptor-10 must provide LDPC");
        hdpc.lu_idssh(None, &params, ldpc.as_ref())
    }

    #[test]
    fn test_raptor10_sys_creation() {
        let k = 50;
        let dmax = 30;
        let code = Raptor10SysCode::new(k, dmax);

        assert_eq!(code.get_params().k, k); // k should equal input k
        assert!(code.get_params().h > 0); // Should have HDPC symbols
        assert!(code.get_params().l > 0); // Should have LDPC symbols
        assert_eq!(code.code_type(), CodeType::Systematic);
    }

    #[test]
    fn test_raptor10_sys_with_default_setting() {
        let k = 100;
        let code = Raptor10SysCode::new_with_default_setting(k);

        assert_eq!(code.get_params().k, k);
        assert!(code.get_params().h > 0);
        assert!(code.get_params().l > 0);
        assert_eq!(code.code_type(), CodeType::Systematic);
    }

    #[test]
    fn test_degree_set_function() {
        let k = 20;
        let code = Raptor10SysCode::new_with_default_setting(k);
        let mut degree_set_fn = code.create_degree_set_fn();

        // Test that the degree set function works
        let sources = degree_set_fn(0);
        assert!(!sources.is_empty());
    }

    #[test]
    fn test_precode_creation() {
        let k = 25;
        let dmax = 15;
        let code = Raptor10SysCode::new(k, dmax);
        let (hdpc, ldpc) = code.create_precode();

        assert!(hdpc.is_some());
        assert!(ldpc.is_some());
    }

    #[test]
    fn cached_hdpc_lu_matches_uncached_hdpc_lu() {
        let cached_code = Raptor10SysCode::new_with_default_setting(1_000);
        let uncached_code = cached_code
            .clone()
            .with_hdpc_type(HDPCType::CodeSchemeR10HDPC);

        let first = hdpc_lu(&cached_code);
        assert!(cached_code.cached_hdpc_lu.get().is_some());
        let second = hdpc_lu(&cached_code);
        let uncached = hdpc_lu(&uncached_code);

        assert_eq!(first, second);
        assert_eq!(first, uncached);
    }

    #[test]
    fn cloned_scheme_shares_hdpc_lu_cache() {
        let code = Raptor10SysCode::new_with_default_setting(1_000);
        let cloned = code.clone();
        assert!(Arc::ptr_eq(&code.cached_hdpc_lu, &cloned.cached_hdpc_lu));

        let expected = hdpc_lu(&code);
        assert!(cloned.cached_hdpc_lu.get().is_some());
        assert_eq!(hdpc_lu(&cloned), expected);
    }

    #[test]
    fn concurrent_clones_share_a_valid_hdpc_lu_cache() {
        let code = Raptor10SysCode::new_with_default_setting(5_008);
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let cloned = code.clone();
                std::thread::spawn(move || hdpc_lu(&cloned))
            })
            .collect();

        let results: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().expect("cache worker panicked"))
            .collect();
        assert!(code.cached_hdpc_lu.get().is_some());
        assert!(results.windows(2).all(|pair| pair[0] == pair[1]));
    }

    #[test]
    fn test_rfc5053_parameters() {
        // Test that RFC 5053 parameter calculations work correctly
        let k = 100;
        let code = Raptor10SysCode::new_with_default_setting(k);
        let params = code.get_params();

        // L = K + S + H, where S = l, H = h
        let l_calculated = k + params.l + params.h;

        println!(
            "K={}, S={}, H={}, L={}",
            k, params.l, params.h, l_calculated
        );

        // Verify parameters are reasonable
        assert!(params.l > 0, "S (LDPC symbols) should be > 0");
        assert!(params.h > 0, "H (HDPC symbols) should be > 0");
        assert!(l_calculated > k, "L should be > K");
    }

    #[test]
    fn test_helper_functions() {
        // Test X calculation
        assert_eq!(calculate_x_val(100), 15); // 15*14 = 210 >= 200
        assert_eq!(calculate_x_val(10), 5); // 5*4 = 20 >= 20

        // Test prime checking
        assert!(is_prime(2));
        assert!(is_prime(3));
        assert!(is_prime(5));
        assert!(!is_prime(4));

        // Test next_prime
        assert_eq!(next_prime(10), 11);
        assert_eq!(next_prime(11), 11);

        // Test binomial
        assert_eq!(binomial(5, 2), 10);
        assert_eq!(binomial(6, 3), 20);
    }
}
