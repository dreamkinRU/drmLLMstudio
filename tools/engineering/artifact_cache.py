"""Verified local artifact cache; never cache execution success or test results."""
import json
from pathlib import Path
from cas import BlobStore

class ArtifactCache:
    def __init__(self, root):
        self.store=BlobStore(Path(root)/"blobs")

    def publish(self, fingerprint, artifacts):
        self._digest(fingerprint)
        if not isinstance(artifacts,dict) or not artifacts:
            raise ValueError("empty artifact set")
        entries={}
        for name,data in artifacts.items():
            self._name(name)
            if not isinstance(data,bytes):
                raise ValueError("artifact must be bytes")
            entries[name]=self.store.put(data)
        manifest={"schema":1,"fingerprint":fingerprint,"artifacts":entries}
        return self.store.put(json.dumps(manifest,sort_keys=True,separators=(",",":")).encode())

    def restore(self, manifest_digest, fingerprint):
        self._digest(fingerprint)
        manifest=json.loads(self.store.get(manifest_digest))
        if not isinstance(manifest,dict) or set(manifest)!={"schema","fingerprint","artifacts"} or type(manifest["schema"]) is not int or manifest["schema"]!=1 or manifest["fingerprint"]!=fingerprint:
            raise ValueError("cache identity mismatch")
        entries=manifest["artifacts"]
        if not isinstance(entries,dict) or not entries:
            raise ValueError("invalid artifact manifest")
        result={}
        for name,digest in entries.items():
            self._name(name)
            result[name]=self.store.get(digest)
        return result

    @staticmethod
    def _digest(value):
        if not isinstance(value,str) or len(value)!=64 or any(c not in "0123456789abcdef" for c in value):
            raise ValueError("invalid fingerprint")

    @staticmethod
    def _name(name):
        if not isinstance(name,str) or not name or any(c not in "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._-" for c in name) or name in (".",".."):
            raise ValueError("invalid artifact name")
