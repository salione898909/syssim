# SysSim static estimate USD 4230.33/month excluding traffic

output "edge_backend" {
  value = google_compute_backend_service.n0.self_link
}

output "orders_endpoint" {
  value = google_cloud_run_v2_service.n1.uri
}

output "cache_endpoint" {
  value = google_redis_instance.n2.host
}

output "db_writer" {
  value = google_sql_database_instance.n3.connection_name
}

output "db_readers" {
  value = google_sql_database_instance.n3_read[*].connection_name
}
