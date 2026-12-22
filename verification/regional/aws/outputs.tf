# SysSim static estimate USD 1136.01/month excluding traffic

output "edge_endpoint" {
  value = aws_lb.n0.dns_name
}

output "checkout_endpoint" {
  value = format("%s.%s", aws_service_discovery_service.n1.name, aws_service_discovery_private_dns_namespace.app_r1.name)
}

output "checkout-west_endpoint" {
  value = format("%s.%s", aws_service_discovery_service.n2.name, aws_service_discovery_private_dns_namespace.app_r2.name)
}
