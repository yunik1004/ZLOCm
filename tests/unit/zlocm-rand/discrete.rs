use super::*;

#[test]
fn poisson_probabilities_cover_the_mass_above_the_cutoff() {
    let (p, size, offset) = poisson_probabilities(3.5);
    assert_eq!(offset, 0, "the table starts at 0 when lambda is small");
    assert!(size > 10 && (size as usize) <= p.len());
    // Each entry is exp(k log lambda - lgamma(k + 1) - lambda), the Poisson probability of `offset + k`.
    let mut factorial = 1.0;
    for (k, &pk) in p.iter().enumerate().take(size as usize) {
        if k > 0 {
            factorial *= k as f64;
        }
        let exact = 3.5f64.powi(k as i32) * (-3.5f64).exp() / factorial;
        assert!((pk - exact).abs() <= 1e-12 * exact + 1e-15, "k={k}");
    }
    let total: f64 = p[..size as usize].iter().sum();
    assert!((total - 1.0).abs() < 1e-9);

    let (_, size, offset) = poisson_probabilities(1000.0);
    assert!(offset > 700 && offset < 1000 && offset + size > 1000, "the table is centred on lambda");
}

#[test]
fn alias_table_reproduces_the_probabilities() {
    let mut p = vec![0.1, 0.4, 0.2, 0.3];
    normalize(&mut p, 4);
    let (probability, alias) = alias_table(&p, 4);
    // Each entry keeps `probability[i] / size` of itself and gives the rest to `alias[i]`.
    let mut mass = [0.0; 4];
    for i in 0..4 {
        mass[i] += probability[i] / 4.0;
        mass[alias[i] as usize] += (1.0 - probability[i]) / 4.0;
    }
    for i in 0..4 {
        assert!((mass[i] - p[i]).abs() < 1e-15, "{mass:?}");
    }
    assert_eq!(cdf(&p, 4), vec![0.1, 0.5, 0.7, 1.0]);
}

#[test]
fn uniform_probabilities_alias_to_themselves() {
    let p = vec![0.25; 4];
    let (probability, _) = alias_table(&p, 4);
    assert_eq!(probability, vec![1.0; 4]);
}
