use super::*;

#[test]
fn a_retired_local_export_cannot_be_imported_with_an_inherited_socket() {
    let source = File::open("/dev/null").unwrap();
    let export = Export::new(source.into()).unwrap();
    let Lease::Local { _local } = &export._lifetime else { unreachable!() };
    let inherited = _local.lifetime.try_clone().unwrap();
    let token = export.token;
    let mut imported = File::from(import(token).unwrap());
    let mut byte = [0];
    assert_eq!(imported.read(&mut byte).unwrap(), 0);
    drop(export);
    assert_eq!(import(token).unwrap_err().kind(), io::ErrorKind::ConnectionRefused);
    assert_eq!(imported.read(&mut byte).unwrap(), 0);
    drop(inherited);
}
