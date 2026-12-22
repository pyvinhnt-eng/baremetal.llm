#include <stdio.h>
#include <stdlib.h>
#include <fcntl.h>
#include <string.h>
#include <sys/ioctl.h>
#include <linux/fs.h>
#include <linux/fiemap.h>
int main(int c,char**v){int fd=open(v[1],O_RDONLY);if(fd<0){perror("open");return 1;}
 unsigned long long pos=0;for(;;){char b[sizeof(struct fiemap)+64*sizeof(struct fiemap_extent)];memset(b,0,sizeof b);struct fiemap*f=(void*)b;
 f->fm_start=pos;f->fm_length=~0ULL-pos;f->fm_extent_count=64;if(ioctl(fd,FS_IOC_FIEMAP,f)){perror("fiemap");return 1;}
 if(!f->fm_mapped_extents)break;for(unsigned i=0;i<f->fm_mapped_extents;i++){struct fiemap_extent*e=&f->fm_extents[i];printf("%llu %llu %llu %x\n",e->fe_logical/512,e->fe_length/512,e->fe_physical/512,e->fe_flags);pos=e->fe_logical+e->fe_length;if(e->fe_flags&FIEMAP_EXTENT_LAST)return 0;}}
 return 0;}
