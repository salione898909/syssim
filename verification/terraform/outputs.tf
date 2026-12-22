# SysSim static estimate USD 4584.01/month excluding traffic

output "edge_endpoint" {
  value = aws_lb.n0.dns_name
}

output "orders_endpoint" {
  value = format("%s.%s", aws_service_discovery_service.n1.name, aws_service_discovery_private_dns_namespace.app.name)
}

output "cache_endpoint" {
  value = aws_elasticache_replication_group.n2.primary_endpoint_address
}

output "db_writer" {
  value = aws_rds_cluster.n3.endpoint
}

output "db_reader" {
  value = aws_rds_cluster.n3.reader_endpoint
}
