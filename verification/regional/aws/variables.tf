variable "region" {
  type    = string
  default = "us-west-2"
}

variable "cluster_name" {
  type    = string
  default = "shop"
}

variable "environment" {
  type    = string
  default = "production"
}

variable "subnet_ids" {
  type = list(string)
}

variable "security_group_ids" {
  type = list(string)
}

variable "subnet_ids_r1" {
  type = list(string)
}

variable "security_group_ids_r1" {
  type = list(string)
}

variable "vpc_id_r1" {
  type = string
}

variable "subnet_ids_r2" {
  type = list(string)
}

variable "security_group_ids_r2" {
  type = list(string)
}

variable "vpc_id_r2" {
  type = string
}


variable "n1_image" {
  type = string
}

variable "n2_image" {
  type = string
}
