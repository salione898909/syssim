import http from 'k6/http';
const rate = Number(__ENV.RATE);
export const options = {
  summaryTrendStats: ['med','p(99)'],
  scenarios: {orders: rate ?
      {executor:'constant-arrival-rate', rate, timeUnit:'1s', duration:'20s', preAllocatedVUs:32, maxVUs:128} :
      {executor:'constant-vus', vus:Number(__ENV.CLIENTS), duration:'20s'}}
};
export default function () {
  http.get('http://edge/order?' + ((__ITER + 37*__VU) % 128), {tags:{name:'order'}});
}
export function handleSummary(data) {
  const m=data.metrics, l=m.http_req_duration.values;
  return {stdout:JSON.stringify({rps:m.http_reqs.values.rate, p50_us:1000*l.med,
    p99_us:1000*l['p(99)'],err_rate:m.http_req_failed.values.rate,
    dropped:m.dropped_iterations ? m.dropped_iterations.values.count : 0})};
}
