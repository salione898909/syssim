# SysSim static estimate USD 1037.57/month excluding traffic

output "edge_backend" {
  value = google_compute_backend_service.n0.self_link
}

output "checkout_endpoint" {
  value = google_cloud_run_v2_service.n1.uri
}

output "checkout-west_endpoint" {
  value = google_cloud_run_v2_service.n2.uri
}
