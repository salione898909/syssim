// SysSim reference tariff v1. Fixed planning assumptions in USD, not provider quotes.
// Each row uses vCPU-hour, GiB-hour, Redis GiB-hour, primary-hour, replica-hour,
// provisioned IOPS-month, public egress GiB. A month contains 730 hours.
pub struct Rates(
    pub f64,
    pub f64,
    pub f64,
    pub f64,
    pub f64,
    pub f64,
    pub f64,
);
pub fn catalog(provider: &str) -> Rates {
    match provider {
        "gcp" => Rates(0.031, 0.0042, 0.045, 0.19, 0.15, 0.004, 0.12),
        "azure" => Rates(0.037, 0.0048, 0.052, 0.21, 0.17, 0.006, 0.087),
        _ => Rates(0.034, 0.0045, 0.048, 0.20, 0.16, 0.005, 0.09),
    }
}
pub fn factor(region: &str) -> f64 {
    match region {
        "ap-southeast-1" | "asia-southeast1" | "southeastasia" => 1.15,
        "eu-west-1" | "europe-west1" | "westeurope" => 1.08,
        _ => 1.0,
    }
}
