// Local plain-HTTP forwarder for the MetaEarth testnet RPC node.
// The CometBFT client inside `med` ignores HTTPS_PROXY and dials directly,
// which fails from this VM. This proxy listens on 127.0.0.1:26659 (plain HTTP)
// and forwards to the real https RPC endpoint via the VM egress proxy.
// Two gotchas handled here:
//   - NewSingleHostReverseProxy does NOT rewrite the Host header, so the ELB
//     saw "Host: 127.0.0.1:26659" and 403'd. We set Out.Host explicitly.
//   - The ELB also 403s X-Forwarded-For, so it is stripped before sending.
// Run: go build -o /tmp/forwarder-bin forwarder.go && nohup /tmp/forwarder-bin > forwarder.log 2>&1 &
package main

import (
	"log"
	"net/http"
	"net/http/httputil"
	"net/url"
)

// stripXFF removes the X-Forwarded-For header the reverse proxy adds.
type stripXFF struct{ rt http.RoundTripper }

func (s stripXFF) RoundTrip(req *http.Request) (*http.Response, error) {
	req.Header.Del("X-Forwarded-For")
	return s.rt.RoundTrip(req)
}

func main() {
	target, err := url.Parse("https://beta-hub-26657.explorer-testnet.me")
	if err != nil {
		log.Fatal(err)
	}
	proxy := &httputil.ReverseProxy{
		Rewrite: func(r *httputil.ProxyRequest) {
			r.SetURL(target) // also rewrites Out.Host to the target host
		},
		Transport: stripXFF{&http.Transport{Proxy: http.ProxyFromEnvironment}},
	}
	log.Println("forwarding 127.0.0.1:26659 ->", target)
	log.Fatal(http.ListenAndServe("127.0.0.1:26659", proxy))
}
