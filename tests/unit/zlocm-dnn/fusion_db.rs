//! `fusion_db`: a plan's network configuration (its fusion find-db key) as MIOpen's `FusionDescription` writes it.

use super::*;
use zlocm_dnn_sys::miopenActivationMode_t::*;

#[test]
fn batchnorm_activation_config() {
    let x = TensorDesc::packed(miopenFloat, &[2, 3, 4, 5]).unwrap();
    let param = TensorDesc::packed(miopenFloat, &[1, 3, 1, 1]).unwrap();
    let mut p = Plan::new(x);
    p.add(FusionOp::BnInference { mode: miopenBNSpatial, param }).unwrap();
    p.add(FusionOp::ActivForward { mode: miopenActivationRELU }).unwrap();
    assert_eq!(
        network_config(&p).unwrap(),
        "2, 3, 4, 5FP322, 3, 4, 5FP32\
         3x1x4x5x2xNCHWxNCHWxFP32xFP32xFP32xFP32xFP32xFP32x0xInfx1x0ActivFwd3"
    );
}

#[test]
fn training_and_backward_configs() {
    let x = TensorDesc::packed(miopenHalf, &[2, 3, 4, 5]).unwrap();
    let mut p = Plan::new(x.clone());
    p.add(FusionOp::BnForward { mode: miopenBNPerActivation, running: false }).unwrap();
    p.add(FusionOp::ActivForward { mode: miopenActivationTANH }).unwrap();
    assert_eq!(
        network_config(&p).unwrap(),
        "2, 3, 4, 5FP162, 3, 4, 5FP16\
         3x1x4x5x2xNCHWxNCHWxFP16xFP16xFP32xFP32xFP32xFP32x1xTrnx1x0x0x0ActivFwd2"
    );
    let mut p = Plan::new(x);
    p.add(FusionOp::BnBackward { mode: miopenBNSpatial }).unwrap();
    p.add(FusionOp::ActivBackward { mode: miopenActivationRELU }).unwrap();
    assert_eq!(
        network_config(&p).unwrap(),
        "2, 3, 4, 5FP162, 3, 4, 5FP16\
         3x1x4x5x2xNCHWxNCHWxNCHWxFP16xFP16xFP32xFP32xFP32xFP32xFP16x1xBwdx1x1x0ActivBwd3"
    );
}
